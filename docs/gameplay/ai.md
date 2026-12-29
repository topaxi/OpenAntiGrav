`05_Track` VENOM and FLASH and `14_Track` RAPIER are `CleanLap` again. One row
reads worse than before the airbrake fix, `07_Track` FLASH `Died` to
`Eliminated` (contact 854 to 869), and it is **a window artefact**: both trees
wreck once mid-run and the new one wrecks a second time at tick 17834, 166 ticks
before the 18,000-tick window closes, while a respawn takes 167. `06_Track` and
`09_Track` lap 1-2 s quicker on every class they were `CleanLap` on. `13_Track`
RAPIER and PHANTOM took more contact (1129 to 1555, 641 to 1347), already `Died`
either way; that is not explained by the change, which drops only three samples
above 0.005 on that circuit's driven line.

**Checked for real corners being discounted.** The world-Y flattening would
misread a banked or past-vertical corner as a valley, so every sample the change
took from above 0.01 to under half was listed on all twelve circuits (lone Ace,
VENOM, the samples its driver actually reads). Every one has a chord with a
climb of at least 0.06 (about 3.5 degrees); none is level ground, and the
largest (`02_Track`, 0.034 over 60 samples at a 59-to-37 degree drop;
`06_Track`, 0.028 over a steepening climb) are the foot of a slope. No evidence
of a dropped banked turn, on those twelve lines. It is a world-Y approximation:
a section that banks past vertical would need the line's own frame.

# Opponent AI

What drives the seven other craft. **A basic driver does, as of 2026-08-11**:
[`oag-ai`](../../crates/ai/src/lib.rs) follows the authored racing line and takes
its speed from the corner ahead, and `Mode::SingleRace` fields a grid because the
mode says so rather than because a test forced one. This page is the recovery
that made that possible, the design it is the first half of, and what is still
unbuilt.

The short version: **the original's opponents do not race.** They follow an
authored line with a damped controller, and their *speed* comes from a schedule
keyed on the player's race position and the gap to the player. Steering is a
craft; throttle is a puppet string. This project keeps the first and replaces
the second - see [what we build instead](#what-we-build-instead).

Per [ADR-0006](../architecture/adr/0006-no-copyrighted-content.md) this page
records **element and attribute names, structure, and which quantity each field
governs**. No tuning value is reproduced; read them off your own disc with the
commands in [evidence](#evidence). Where the *shape* of a table matters to an
argument below it is described in words - "the spread is a few points", "several
times larger" - because the finding is the coupling, not the number.

## Which classes a controller covers (2026-10-12)

AI opponents exist only for a class something defines how to fly. This
project's driver is verified on VENOM, FLASH, RAPIER, PHANTOM and Pure's VECTOR
(`oag_ai::coverage::PROJECT_DRIVER_CLASSES`); the original's driver on the
classes its title's own AI tables author (2048's SUPERPHANTOM included, campaign
only). A race on any other class - RACE REMIX on Super Phantom - runs with no
opponents and its setup screen says why ([menus.md](../architecture/menus.md)).
The set is data on the controller, not a title branch.

## Read this first: what is recovered and what is ours

| Piece | Status | Confidence |
| --- | --- | --- |
| The parser chain and the per-class struct layout | **recovered** - see [ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md) | 88 |
| The steering controller's schema and its per-class split | **recovered**, from shipped data | 88 |
| The racing line and AI corridor the controller follows | **recovered** - see [track.md](../formats/track.md) | 92 |
| That AI speed is scheduled rather than driven | **recovered**, from shipped data | 85 |
| Pulse's four speed blocks, and which two read the player | **recovered**, corroborated PSP and PS2 | 90 |
| Pure's earlier model as its executable flies it: a per-slot cruise speed, a per-track speed tweak, one field-wide zone multiplier (`Zone`/`LeadZone`), fatigue and a launch blend; `TailZone` and `<NewStats>` never read | **measured** (2026-10-12), 1,688 of 1,689 PPSSPP samples - see [Pure](#pure-a-sibling-driver-2026-10-12) | 94 |
| That `BaseStartThrust` is authored and never read | **recovered** | 90 |
| What the numbers *mean* - units, and what `AIThrust` multiplies | **recovered** (2026-10-11): percent of the player's own full throttle, written to the craft's control record and run through the same engine; distances are `racer+0x240` lap-progress units - see [ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md) | 92 |
| **The opponent drives the player's physics**: its driver's control record (`driver+0x08`) is the craft's registered input source | **measured** (2026-10-11), every opponent's `craft+0x3c` read live | 92 |
| **But a kinematic rail sits on top**: `Ai_SnapToLane` writes the body's position and velocity toward the planned lane every tick the craft is fast, grounded and contact-free | **measured firing** (2026-10-11): every opponent every tick, steady-state move about `0.01` units; how much of the line it holds, against the steering, is not separated | 90 |
| The thrust law (`AI_ComputeOpponentThrust`): place-indexed base, formation gap, field-wide rubber band, the `100` cap near the player, skill interpolation | **measured** (2026-10-11): 1,140 live samples at two skills (Single Race, `g_skill_level` 0 and 2) reproduced to `1e-3`; the unity multipliers, `WhenBehind` below its clamp and the ship-state gate are not discriminated by those samples | 94 |
| The rubber band's direction: `WhenLeading` (the player leads every opponent) **adds**, `WhenBehind` (every opponent leads the player) **subtracts** | **measured** (2026-10-11), agrees with HD's static read | 94 |
| Pack swapping and the spread wander (`AiManager_ShufflePack`, `Ai_UpdateSpreadWander`), keyed on the integer difficulty | **measured** (2026-10-11): the wander recomputes on all 1,140 samples to `5e-7`; the shuffle's row and swap parity checked at both levels | 92 |
| One driver's thrust, lane choice and fork choice a tick, round-robin over the field | **measured** (2026-10-11) | 92 |
| The steering controller (`Ai_ComputeControls`): lookahead aim, cross-track shift, damped heading error, saturation into the airbrakes | **recovered**, instruction-level, not traced | 85 |
| The lane planner (`Ai_PlanLane`): nine lanes in the AI corridor, a random preferred lane, contact push, a rate-limited 80-slot lane ring | **recovered**, instruction level for the ring fill and the band (2026-10-12), the rest static | 82 |
| `xtrackMax` and `xtrackDamp` are parsed and never read on Pulse | **recovered**, static | 70 |
| `SplinePt.unk_0x5c/0x5d` (an authored lane **exclusion** band: the target is kept out of it, on the side it started) and `unk_0x66` (a speed floor) | **recovered**, static, the band's direction at instruction level (2026-10-12); only `07_Track` authors a band and only `06_Track` a floor | 75 |
| Where the rail sits in the frame: one `AiManager_Update` per `Body_StepWorld` | **measured** (2026-10-12): the round-robin counter advanced by one at each of 40 consecutive world steps | 90 |
| **The original driver, built**: `oag_ai::original`, flown by Pulse's campaign opponents | **built** (2026-10-12), see [built](#built-2026-10-12-oag_aioriginal) | - |
| The sign convention on Pure's `Position` attribute: the nearest opponent's distance **ahead of** the player, negative behind | **measured** (2026-10-12): the zone law reproduced on 633 frames, see [psp-pure-usa/ai-controls.md](../ghidra/functions/psp-pure-usa/ai-controls.md#the-zone-multiplier) | 88 |
| Which of Pure's two per-class blocks the engine reads: **the legacy one**; `<NewStats>` is parsed and gated off by a byte initialised `0` with no writer, on both pressings | **measured** (2026-10-12): the byte reads `0` in a race - see [Pure](#pure-a-sibling-driver-2026-10-12) | 94 |
| Which side of a fork an opponent takes: a fair coin per craft per fork, `rand() & 0x100`, held to the merge | **recovered** (2026-10-05), same law in Pulse, 2048, HD and Omega - see [branch choice](#branch-choice-at-a-fork) | 84 |
| Weapon selection and firing | **recovered** (2026-08-17); **the fire half is ported** for the forward weapons (2026-10-03, `oag_ai::weapon_ai`). `WeaponAi_DecideFireOrAbsorb` (`0x088518b4`) rolls the authored odds against two five-entry rate tables on every call, and an aimed weapon also needs a craft in its predicted path. The absorb half is not ported. See [weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#the-fire-half-at-instruction-level-read-2026-10-03) | 85 |
| **Everything under [what we build instead](#what-we-build-instead)** | **ours** | - |

The rows marked **measured** were run under PPSSPP on 2026-10-11 (lane
`orig-ai-pulse`); the rest rest on decompilation, shipped data agreement and
string evidence, which the [rubric](../reverse-engineering/confidence-rubric.md)
caps below 95. The parser is on
[ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md); the consumer side,
the driver as a whole, is on
[ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md), and the
implementable summary is [the original driver](#the-original-driver-recovered-2026-10-11)
below.

## Evidence

Two XML resources, both named as literals in the PSP executable's string table
and both readable straight off the disc:

```sh
just wad cat --expand data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad 'Data\XML\AIControlStats.xml'
just wad cat --expand data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad 'Data\XML\AIRaceStats_phantom.xml'
just wad cat --expand data/images/pure-psp-usa.chd:PSP_GAME/USRDIR/Data.wad  'Data\XML\AIRaceStats.xml'
```

Pulse splits race balancing into four entries, one per speed class
(`AIRaceStats_venom|flash|rapier|phantom.xml`); Pure ships a single
`AIRaceStats.xml` holding all five of its classes. Both ship one
`AIControlStats.xml`, keyed by class inside. The executable also carries every
tag name below as a separate string, which is what says these files are read
rather than left over.

**The PS2 build is a corroborating second binary.**
`Data\XML\AIRaceStats_phantom.xml` in `54748/WADS2.WAD` on `pulse-ps2-eu.chd`
carries the same schema *and the same values* as the PSP disc, field for field.
That is what lifts the Pulse rows above to 90.

## Steering: a lookahead controller with a cross-track term

`AIControlStats.xml` gives one `<Controller>` per speed class:

| Attribute | What it governs |
| --- | --- |
| `LookAheadSecs` | how far down the line the aim point sits, in seconds of travel |
| `SteerMul` | proportional gain on the heading error to that point |
| `SteerDamp` | damping on the same |
| `xtrackMul` | proportional gain on cross-track error - distance from the line |
| `xtrackDamp` | damping on the cross-track term |

Two error terms, each with a gain and a damping constant, summed into a steering
command: where the craft is *pointing* versus a lookahead point, and where the
craft *is* versus the line. Across the four Pulse classes the cross-track gain
**falls** and its damping **rises** as the class gets faster, which is what you
tune when the faster classes are oscillating about the line.

**This is the same controller shape as the pure-pursuit steerer already in the
tree** - `oag_trace::replay::drive_with` and `oag-trace plan`, see
[autopilot-planning](../tools/autopilot-planning.md). The lateral half of the AI
is therefore close to built; the longitudinal half is the gap.

**The line it follows is authored track data, not something to compute.** Every
`SplinePt` in the `WO Track` node carries `racing_line`, `ai_bound_left` and
`ai_bound_right` - a line plus a corridor around it, decoded and validated
across 34,261 control points on all 40 track files. See
[track.md](../formats/track.md#control-points). The resource is published at
runtime under the name `"AI track data"` - a name that occurs 21 times in the
executable's string table, once per allocating site, so it identifies the
subsystem rather than a single function.

Pure ships a **second** controller per class, `<ControllerPO>`, with an
attribute `Controller` does not have (`xtrackMax`, a clamp on the cross-track
term) and markedly higher gains. **It has no consumer** (2026-10-12): `ControllerPO`
is not a string in either Pure executable, and the class parser matches element names
exactly (`strcasecmp`), so only `<Controller>` is read
([psp-pure-usa/ai-controls.md](../ghidra/functions/psp-pure-usa/ai-controls.md#the-cast)).
The earlier hypothesis, the Autopilot pickup, is retired: Pure's autopilot is the
same driver registered as `"autopilot input"`, on `<Controller>`'s gains. `PRO_STATS_AUTOPILOT`, `Autopilot` and `autopilot input` all
appear in both string tables. Pulse's file has no `ControllerPO`.

## Speed, in Pulse: four blocks, two of them player-coupled

`AIRaceStats_<class>.xml` holds one `<RaceBalancing>`, with four blocks under
it. Two read the player's state and two do not - and **the split does not follow
the element names**, which is the single most important thing on this page.

| Block | Input | Player-coupled |
| --- | --- | --- |
| `PosBalancing` | the player's current race position | **yes** |
| `RubberBanding` | the gap to the player | **yes** |
| `StartStats` | the craft's own grid slot | no |
| `SkillScale` | the chosen difficulty | no |

### `PosBalancing`

Eight rows, `PlayerInPos1` through `PlayerInPos8`, each carrying `AIThrust` and
`SpreadDist`. The AI's baseline thrust and the field's spread are indexed by
where *the player* currently is.

The gradient is small in Pulse - a few points of thrust between the player
leading and the player last, in every class - and `SpreadDist` peaks in the
middle of the range, so the field is held tightest when the player is at either
end of it. Small or not, **this is difficulty adjustment keyed on the player,
and it lives outside the element called `RubberBanding`.** A configuration
switch that gates only the element with that name would leave this running.

### `RubberBanding`

Two rows, `WhenLeading` and `WhenBehind`, three attributes each:

| Attribute | What it governs |
| --- | --- |
| `SpeedMul` | how much speed adjustment per unit of gap |
| `MinSpeedChangeDist` | the dead band - no adjustment inside this gap |
| `MaxSpeedChange` | the clamp on the total adjustment |

The obvious reading: past a gap of `MinSpeedChangeDist`, adjust speed by
`SpeedMul` times the gap, clamped to `MaxSpeedChange`. The two rows are **not
symmetric**: the shipped `WhenBehind` multiplier is several times the
`WhenLeading` one, in all four classes and on both discs. The catch-up is the
point; the hold-back is a courtesy. The dead band and the clamp are the same for
both directions, and the clamp is larger in the two faster classes.

**Measured 2026-10-11: the direction is the code's, below, not the obvious
reading above** - and both terms are field-wide, the same for every opponent,
because the gap they read is the smallest over the whole field
([ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md#measured-2026-10-11)).
The 2026-10-08 static read that first said so:

**The direction above is questioned by the code (2026-10-08, confidence 70).**
Read in HD's `AI_ComputeOpponentThrust`, which is Pulse's line for line, the
`WhenLeading` term is *added* when the player leads every opponent by more than
the dead band, and the `WhenBehind` term is *subtracted* when every opponent
leads the player. So the larger multiplier eases the field off for a player
who is behind, and the smaller one is the catch-up. It rests on the progress
field growing forward; see
[ps3-hdfury-eu/ai-stats.md](../ghidra/functions/ps3-hdfury-eu/ai-stats.md#the-thrust-law-pulses-with-four-changes).
HD, 2048 and Omega author these rows with Pulse's own values.

### `StartStats` and `SkillScale`

`GridPlace1` through `GridPlace8` carry `StartBoost` and `BaseStartThrust`, so
the launch is staggered by grid position rather than by anything the player
does. Both attributes fall monotonically toward the back of the grid, and the
two faster classes launch the whole field softer than the two slower ones.

**`BaseStartThrust` is never read.** `AiStats_ParseStartStats` compares each
attribute against the literal `BaseThrust`, exactly, and every shipped file on
both discs authors `BaseStartThrust` - so the field it would fill stays at its
default and only `StartBoost` varies by slot. Confidence 85, and the argument is
that the parser's names and the shipped names agree character for character on
all fourteen other attributes. See
[ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md#basestartthrust-is-authored-and-never-read).

`SkillScale` holds the three difficulty settings the front end exposes - the
`AI n` row documented in [race-modes](race-modes.md), stored as `SkillLevel` and
`DifficultyRC`. Each `SkillScalePoint1..3` carries a `ThrustOffset`, a
`ThrustMultiplier` and a `SpreadMultiplier`. **Only the offset varies**: both
multipliers are shipped at unity for every class on both discs, which makes them
tunables that were exposed and never used. The offsets are a handful of thrust
points either side of zero, and the spread between the easiest and hardest
setting narrows as the speed class rises.

`SkillScalePoint<N>` and `AIPackSwapping<N>` turn out to be **one record**: both
families are written at the same index with the same `0x18` stride, so a
difficulty level is six fields split across two elements for authoring
convenience. Pack swapping is part of the difficulty setting, not a system
beside it.

**The consumer is found, `AI_ComputeOpponentThrust`
(`0x08855904`) - see
[ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md#the-skillscale-consumer-ai_computeopponentthrust)
- and it confirms the table above rather than moving it.** `SkillScale`'s
`ThrustOffset` is added inside the identical per-tick computation as
`PosBalancing`'s `SpreadDist` and `RubberBanding`'s leading/behind term, so
this project's own refusal to port either still covers `SkillScale`'s raw
number too: it cannot be pulled out of that function without carrying the
player-coupled terms along with it. What *is* now wired, one level up, is
the campaign's own contribution to `AI_ResolveSkillScale`'s **return
value** - a position on the track's `SkillScaleValue` curve
(`oag_tables::track_stats::resolve_skill_scale`), which a campaign cell's
own `skillEasy`/`skill`/`skillHard` places on. `oag_ai::Difficulty::tune_at_scale`
is this project's own (**chosen, not measured**) reading of what that
position should mean for the four axes below - continuous, so a cell's own
authored position is not quantized to the nearest named tier, and bounded
to `Novice..Elite` since the campaign's own three-rung vocabulary never
names a fourth, harder setting either
(`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`'s `HARD ≡ ELITE`
finding). Measured on the real disc, same seed, opponents alone on the
circuit: `16_Track`'s `grid0_2_1` best-laps 51.3s at Easy and 43.0s at
Hard - `crates/raceplay/tests/campaign_skill_scale_ground_truth.rs`.

A reversed circuit's cell takes the curve off `stats_reversed.xml`, as
`TrackStats_Load` opens it
([race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md)). On the
shipped cells the two files differ (2026-12-27, the same test): all 53 reversed
skill cells of Pulse PSP USA and EU, 39 of 49 on PS2 EU, and 16 of 20 on HD/Fury
and on Omega resolve another scale on at least one rung. No disc here holds a
Pulse PS2 USA image.
Omega: ported (its HD and Fury cells go through the campaign screen, the same
read; it mounts no add-on campaign).

2048's downloadable HD and Fury cells launch off a map and open no campaign
screen. The original applies the curve to them
([ai-controls.md](../ghidra/functions/vita-2048-eu-v104/ai-controls.md), "A
downloadable campaign cell"), so `Session::arrange_race` resolves the scale from
the `stats.xml` the race load reads (2026-12-27). Without it they flew `2.0`. On
the EU packages all 87 cells with opponents resolve another value on at least one
rung: HD's 35 on all three, Fury's 52 on Easy and Medium and 50 on Hard
(`vita_2048_dlc_menus_ground_truth`), from `-2.72` to `9.50`. Ubermall authors no
curve and takes the parser's `1, 2, 3`.

The widest move, HD `grid7_4_2` at Hard (Moa Therma, Phantom, `2.0` to `9.5`),
three seeds each way, in a raceplay harness rather than off the map (the scale
forced to `2.0` and `9.5`, level 2, default laps, the player's craft on
autopilot), finish in seconds after the green light:

| Seed | Autopilot, before / after | Finishing opponents, before | Finishing opponents, after |
| --- | --- | --- | --- |
| 1 | 108.6 / 108.9 | 117.0 to 119.1 (6 of 7) | 113.3 to 115.0 (5 of 7) |
| 2 | 108.6 / 108.4 | 116.4 to 118.2 (5 of 7) | 111.4 to 113.8 (5 of 7) |
| 3 | 108.7 / 109.0 | 116.7 to 119.1 (5 of 7) | 111.4 to 113.4 (7 of 7) |

The nearest opponent moves from 7.8 to 8.4 s behind to 2.4 to 4.4 s behind. The
opponents that did not finish had no shield left.

Alongside them sit `AIPackSwapping1..3`, one per skill level, with
`numAIPositionSwaps`, `numIntermediatePositions` and `intermediateOffsetSize`.
The reading is that opponents hold assigned slots in a pack and are shuffled
between them a bounded number of times per race, through intermediate slots so
that a swap looks gradual. **That is choreography, not racing** - and the counts
rise with the difficulty setting, so "harder" partly means "the pack churns
more".

## Speed, in Pure: the model Pulse cut down

Pure's `AIRaceStats.xml` is the more interesting document, because Pulse reads
as a simplification of it and the parts that were dropped say what was not
working.

Each of Pure's five classes appears **twice**: a legacy block, and a `<NewStats>`
block that supersedes it in structure. **The engine reads the legacy block**
(2026-10-12): both are parsed, and a byte initialised `0` with no writer keeps every
reader on the legacy half, see [Pure](#pure-a-sibling-driver-2026-10-12). The list
below describes the files; what the opponents fly is that section.

What Pure has that Pulse does not:

- **`ZoningStats`** - a piecewise curve of `SpeedPercent` against `Position`,
  six points, where `Position` is an along-track offset relative to the player.
  Separate curves for the pack (`Zone1..6`), for the race leader
  (`LeadZone1..6`) and, in `<NewStats>` only, for the back marker
  (`TailZone1..6`). In `<NewStats>` the pack curve is flat - no adjustment at all
  for a mid-field craft - and every point of adjustment lives in the lead and
  tail curves instead, boosting at the far negative end and cutting at the far
  positive end. Speed as an explicit function of distance to the player is as
  direct a statement of the mechanism as the data gets.
- **`FatigueStats`** - `FatigueStartTime`, `FatigueDecayTime`,
  `FatigueMultiplier`, `RestoreRate`, and a window with `FatigueZoneFront` and
  `FatigueZoneBack`. An opponent that sits inside a window around the player for
  the start time begins to tire and falls away over the decay time, recovering
  at the restore rate. Shipped identically in every class, in both blocks. This
  is an anti-camping rule: it stops one craft welding itself to the player's
  tail for a whole lap.
- **`MasterSpeedTweak`**, a global `min`/`max` pair, shipped degenerate - both
  ends equal, so it scales nothing.
- **`GridSpread distance`** and, in `<NewStats>`, `ShipSpacingVariation` with a
  `min`, a `max` and a `trailingFieldMultiplier` - how far the field is strung
  out, and by how much that varies toward the back.
- **`StartStats` with a `NormalRaceSpeedMax`/`NormalRaceSpeedMin` band** per grid
  slot in the legacy block, rather than a single number, so each craft draws a
  cruise speed inside a range. `<NewStats>` replaces the pair with Pulse's later
  `BaseStartThrust` plus a `StartBoostSpeed`.

And the size of the difference in the one block they share: **Pure's
`PosBalancing` gradient across the eight player positions is several times
steeper than Pulse's**, in the same attribute, with the same meaning. Between
2005 and 2007 the player-position coupling was cut hard, the zone curves and the
fatigue rule were dropped, and a flat gap-based `RubberBanding` block took their
place. Read charitably, that is a studio deciding the visible elastic was worse
than the alternative and reaching for a smaller, blunter version of it.

Pure's `GridPlace8` row is anomalous in every class and in both blocks - it
breaks the monotone gradient the other seven follow. Unexplained; the plausible
readings are the player's own slot or an unused eighth entry.

## What is not known

None of these block writing our own AI. All of them block *reimplementing the
original's numbers*, which is a thing this page deliberately does not propose
doing.

1. ~~**Units.**~~ **Answered 2026-10-11**: `AIThrust` is percent of the
   player's own full throttle on the craft's own engine stats (above `100` it
   also lifts the acceleration cap), and the distances are lap-progress units;
   see [the original driver](#the-original-driver-recovered-2026-10-11). The
   original text: `AIThrust` - per cent of what? The class's own top thrust, a shared
   constant, the player's current thrust? `MaxSpeedChange` and
   `MinSpeedChangeDist` - track units, spline distance, per cent? **The parser
   is now read in full and it does not answer this**: it stores each attribute
   at a known offset and never uses it. The consumer is a separate function and
   is not identified - the call graph does not resolve in this region, for the
   reason [ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md#read-this-first-this-regions-addresses-are-unrelocated)
   records.
2. ~~**Sign convention** on Pure's `Position`.~~ **Answered 2026-10-12** (measured,
   88): `Position` is the nearest opponent's distance ahead of the player, so
   negative is an opponent behind - the reading above.
3. ~~**Which of Pure's two per-class blocks is live.**~~ **Answered 2026-10-12**
   (measured, 94): the legacy block, see [Pure](#pure-a-sibling-driver-2026-10-12).
4. ~~**`ControllerPO`'s consumer**~~ **Answered 2026-10-12**: none; it is never
   parsed, see above.
5. **Weapon AI.** `Data\XML\WeaponAIstats.xml` is a sixth AI file that
   `AiStats_LoadAll` does *not* load. **Its loader is found** (2026-08-17):
   `WeaponAiStats_Load` (`0x08851d88`), called from `AiStats_LoadAll`'s own caller
   on the very next line. The schema is three floats a weapon -
   `useAgainstPlayer`, `useAgainstAI`, `absorb` - and the shipped values are
   nearly uniform, which briefly led to a wrong conclusion that nothing read it -
   **retracted**: `FUN_088518b4` reads it about 400 times a second and compares
   the values against a normalised random draw, so near-uniform weights are
   probabilities rather than dead data. This *is* the fire-or-absorb decision.
   What is open is naming the reader and its caller. See
   [ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md#the-sixth-ai-file-weaponaistatsxml).

**Where the next session starts** (2026-10-11: superseded, the consumer is
found and measured, see [the original driver](#the-original-driver-recovered-2026-10-11)):
the consumer, not the parser. The parser is
done - nine functions, named, with the full struct layout on
[ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md). What is needed is
whoever reads `+0x68` and `+0xa8` off a class record, and the ordinary route to
it (callers of the loader) is blocked by that page's unrelocated-address
problem. A live read under PPSSPP is the cheaper option, and it would settle the
units at the same time.

## The original driver, recovered (2026-10-11)

A decision of 2026-10-11 gave the campaign a third AI mode:
**the original's own opponent, rubber banding included**, beside this project's
driver and this project's driver on the cell's `SkillScale` curve (already on
main). Since 2026-10-13 it is not campaign-only: [it flies every race with
opponents by default](#which-ai-flies-2026-10-13). This section is that mode's specification
in words; the formulas, addresses and the live measurement are on
[ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md). **Built
2026-10-12** as `oag_ai::original` and flown by every Pulse campaign race; see
[built](#built-2026-10-12-oag_aioriginal) below for what it reproduces, what is
mapped onto this engine, and what it does not do yet.

### What an original opponent is

1. **A driver writes the player's control record.** Steer, thrust, two
   airbrakes and pitch on the `0..100` scale, into a record the craft registers
   as its input source exactly as the player's pad record is. The craft then
   runs the **same** engine, airbrake, steering and pitch physics as the
   player's. Thrust is a throttle percentage, and above `100` it also lifts the
   engine's acceleration cap. Measured.
2. **A rail keeps it on its lane.** After the controls, `Ai_SnapToLane` moves
   the rigid body directly: up to 70 % of the lateral distance to the lane point
   and 17.5 % of the sideways velocity per tick, blended in once the craft is
   above 50 u/s, within 14 units of the surface point and touching nothing, and
   dropped at once on contact. Orientation is never written. It fires on every
   tick (measured); in steady state the move is about a hundredth of a unit,
   and whether that is the rail holding the lane or the steering already
   holding it is not separated. It sits between a tick's controls and the
   next world step: exactly one `AiManager_Update` runs per `Body_StepWorld`
   (measured, below). **This is the one place the original bypasses physics,
   and it is reproducible**: a deterministic vector correction on position and
   velocity, which `oag-physics` would have to accept from outside.
3. **The lane is planned, not the racing line.** Each opponent holds a lane in
   `[-1, 1]` across the authored AI corridor (`0` the racing line, `+/-1` the
   bounds), chosen from nine candidates by a weak pull to the line and a strong
   pull to a **random preferred lane** re-drawn about once every 400 ticks
   (biased toward the edges), pushed sideways by contacts, kept **out of** an
   optional authored band per track point (an obstacle zone, read at
   instruction level 2026-10-12; it was written as a hold before), and laid out ahead in an 80-slot ring
   (one slot per 1/4000 lap) with a rate-limited lateral velocity.
4. **The steering controller** aims at the lane point a lookahead of
   `LookAheadSecs` of smoothed speed ahead (at least 15 units), shifts the aim
   across the track against the cross-track error (`xtrackMul`), takes the
   heading error to that point from a yaw-predicted nose, and outputs
   `(error + SteerDamp * d error) * 950 * SteerMul` clamped to `+/-100`, with
   the excess beyond `100` becoming the airbrake on that side
   (`(|steer| - 100) * 80 - 10`). Airborne it also pitches toward the track
   tangent. Steering runs every tick; an authority factor ramps it in over 40
   ticks.
5. **The thrust is a schedule, and it reads the player.** On one tick in eight
   (round-robin over the field) each opponent sets its throttle to
   `AIThrust[player's place - 1]`, corrected toward a formation slot ahead of
   the racer just in front of the player (spacing `SpreadDist[player's place - 1]`
   per unit of its `spread`), plus the field-wide rubber band (opponents speed up
   while the player leads everyone by more than the dead band, ease off while
   everyone leads the player), shifted and scaled by the skill curve, capped at
   `100` near the player after 20 s, held until its next turn. Below an
   authored per-point speed, it is forced to full throttle.
6. **The formation moves over the race.** `spread` starts as `8 - grid slot`,
   slides linearly to a shuffled order (`numAIPositionSwaps` random adjacent
   swaps, keyed on the **integer** difficulty), and wanders by up to
   `intermediateOffsetSize`, re-drawn `numIntermediatePositions` times a race.
   Measured.
7. **Weapons and forks are already ported** ([weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md),
   [branch choice](#branch-choice-at-a-fork)).

### `OriginalDriver`: the sketch it was built to

**Chosen, not measured** - the shape below is this project's proposal for
carrying the recovered law, not something read off the original. The build
follows it; where it departs, [built](#built-2026-10-12-oag_aioriginal) says so.

- **Where.** `oag_ai::original`, beside `Driver`, sharing nothing with it but the
  output type. `Field` picks one per race from the mode: the campaign gets
  `OriginalDriver`, everything else keeps `Driver` (rule: never a
  player setting).
- **Read from the disc, never transcribed** (ADR-0006): `AIControlStats.xml`
  (`SteerMul`, `SteerDamp`, `LookAheadSecs`, `xtrackMul`) and the whole of
  `AIRaceStats_<class>.xml` (`oag_tables::ai_race_stats::parse_class_race` reads
  all of it, `oag_tables::ai_control_stats` the controller; both are
  [formats/ai-tables.md](../formats/ai-tables.md)). The skill scale is the existing
  `AI_ResolveSkillScale` port; the shuffle also needs the integer difficulty,
  which in the campaign is the cell's browsed rung (`CellSelection_CommitSelection`
  writes it to the same `SkillLevel` global, `race-campaign.md`).
  Per track point it needs `unk_0x5c`, `unk_0x5d` and `unk_0x66`, which
  `oag_vex::track::SplinePoint` now carries (census in
  [formats/track.md](../formats/track.md)). The executable constants
  (`950`, `80`, `10`, `0.0676`, `-0.0206`, `0.7/0.3`, `1.5`, `15`, the `0.08`
  gain decay, `350`, `1000`) are code, cited to `ai-controls.md`.
- **Field state.** The round-robin index (`0..7`), the shuffle-done flag, the
  race start progress. One `Rng` stream for the field, seeded from the race
  seed, used in a fixed order: the shuffle's swaps at race start, then per
  tick the wander draws and the preferred-lane draws in craft order.
- **Per-driver state.** Last heading error; smoothed speed; authority; the lane
  ring (80 `f32` plus head slot, head index, count) and lateral velocity; nine
  smoothed lane scores; preferred lane; contact push; band side; rail blend and
  rail time; held thrust; the wander (`start`, `end`, phase, segments,
  amplitude, previous and next offsets, `spread`); last forward for pitch.
- **Per-tick inputs.** Own pose, velocity, angular velocity, ground fraction,
  contact list; own projected track sample with its cursor and excluded fork
  path; a track sample at an arbitrary progress along that branch; lap length;
  race time, laps; every racer's lap-progress, place, finished flag and
  `spread`; which craft is the player and its ship state.
- **Per-tick outputs.** `ShipControls` (the `0..100` values divided down at the
  existing `CONTROL_RANGE` boundary), and a `RailCorrection { velocity,
  position }` the composition root applies to the body. Applying it is the one
  change `oag-physics` needs: an explicit "set velocity and position" on a
  craft's body, called at the point in the frame the original calls it.
- **Determinism.** The steering uses `sin`/`cos` of the predicted yaw
  (`oag_core::math::sin_cos` exists for this) and the wander and lane draws use
  `rand()` (the seeded `Rng`): never libm or OS entropy
  (`docs/architecture/determinism.md`). `dt * 60` is exactly `1` at the fixed
  60 Hz tick, so the derivative divides by `1`; keep it literal. The two
  per-tick exponential smoothings (`0.95/0.05`, `0.9/0.1`) and the authority
  ramp are order-sensitive `f32` sums: write them exactly as recovered, no
  reassociation. `HashMap` iteration must not order the field: the racer table
  order is the round-robin order.
- **What it does not reproduce faithfully, by design.** The original's variable
  timestep (ADR-0007): its per-tick constants are per-frame at 60 Hz, which our
  fixed tick matches. Anything the open list below leaves unread.

### Built (2026-10-12): `oag_ai::original`

| Piece | Where | Reproduced how |
| --- | --- | --- |
| `AI_ComputeOpponentThrust` | `original::opponent_thrust` | In the order `scripts/psp-ai-thrust.py --predict` recomputes it; ten unit cases match that script's own `predict_one` **to the bit** on a synthetic table with non-unity multipliers, so the `AIThrust[0]` pivot and `SpreadMultiplier` are pinned too |
| `Ai_UpdateSpreadWander`, `AiManager_ShufflePack` | `original::Wander`, `original::shuffle` | As recovered; the live sample's wander state recomputes to `5e-6`. The shuffle reads the cell's rung (Easy `0`, Medium `1`, Hard `2`) |
| `Ai_PlanLane`, the lane ring | `original::Planner`, `original::Ring` | Read at instruction level for this build: the ring is nearest-slot (`AiLane_At` does not interpolate), and the fill's rates are built at runtime from one `a = 0.001` (`a * 0.9` up, `1.1 * a` reverse, brake once `v^2 * (0.5 / a)` reaches the distance, clamp `a * 15`). The candidate choice's first, global pass is overwritten by its local search and is not repeated |
| The lane band | `Planner::keep_out_of_band` | **An exclusion zone**: `0x08855708..0x0885571c` cap a target that began under the band's middle at `lo` and lift one above it to `hi`. Only `07_Track` authors one |
| `Ai_ComputeControls` (steer, airbrakes), `Ai_ComputePitch` | `original::steer`, `original::pitch` | As recovered; `last_forward` refreshes only while airborne (decompile). The yaw prediction uses `oag_core::math::sin_cos` |
| `Ai_SnapToLane` | `original::Rail` and `oag_physics::rail::apply` | Velocity and position only. Applied between the opponent's controls and its physics step |
| `AiManager_Update` | `original::Field` | Round robin of period eight over the slots, the shuffle on the first tick, one seeded generator of the field's own |
| Campaign only | `oag_raceplay::RaceSim::use_original_ai`, called from the campaign launch | Keyed on the campaign cell, at the cell's resolved skill scale or the race's ambient one; a title opts in through `oag_title::RaceDefaults::original_opponent` (Pulse and HD) |
| A title's variant | `original::Laws`, from `oag_title::RaceDefaults::original_driver` | `Laws::PULSE` is Pulse; HD's five branches as data, [below](#hd-the-same-driver-five-gated-branches-2026-10-12) |

**Where the rail sits, measured.** `AiManager_Update` (vtable `0x08ac9f20`, slot 4)
and the world step `FUN_0884e5bc` (vtable `0x08aca218`, slot 4, which calls
`Body_StepWorld` once with `dt` clamped to `0.06666`) are two objects of one
base class, both updated through their vtables. PPSSPP v1.20.4 only fires the
most recently added breakpoint, so the two cannot be interleaved in one run;
instead `AiManager`'s round-robin counter (`mgr+0xa8`) was read at each of 40
consecutive `Body_StepWorld` entries in a Single Race: it advanced by exactly
one every time. One AI update per world step, so the rail (inside the AI
update) lands between this tick's controls and the next step, which is where
`oag-raceplay` applies it. Confidence 90.

**Mapped onto this engine, not measured** (each said where it happens, in
`oag_raceplay::original_ai`): the craft's own sample is its nearest spline
sample projected onto the segment to the next; its lap progress is the course
distance over the course length, and race progress is `Standing::distance`;
the lookahead walks the sample table `1.5 * max(speed * t, 15)` units, which is
the original's progress offset at a uniform parameterisation; the contact list
is the last step's wall response (non-floor contacts put on the resolved
normal's side; craft-to-craft contacts are not in it); race time starts at the
green light (the capture's leader had covered 1,211 units by `8.5` s, which
agrees); the racer table is the slot order with the player last on the grid.

**Against the live capture** (`original_ai_ground_truth.rs`: Talon's Junction,
VENOM, full grid, player parked in eighth, the capture's scenario). What does
not depend on this engine's physics matches: the racer one place ahead of the
player reads `75.0` at skill `3.0` on every turn, as `hard-park` logged from
`8.48` s; the upper stop reads `101.7`; at skill `0.9` the lowest throttle is
`34.6`, as `easy-park` and `easy-auto` logged. The field gets round in four
laps in 200 s with no respawn and no wall damage. **What does not match**: how
fast the field closes into formation. In `hard-park` the medians fall from `95`
(8 s) to `48` by 10 s with the median gap at `-25` to `-48` (the opponents
overshoot their slots onto the lower stop); ours hold `75` to `102`, on or
behind their slots, over the same window. At skill `0.9`, 64.6 to 70.6 s:
original median `50.2`, ours `60.5`. Airbrakes are not the cause (on for 0.0 to
0.1 % of samples), and the throttle reaches the engine unclamped (the engine
state reads `101.7` on the upper stop, asserted). Open.

**Relaunches keep it.** Race Again and a tournament's next leg re-arm the cell
and its rung from the finished stage, and (since this build) its skill scale,
which the campaign tuning had also been dropping on a relaunch. A multi-leg
cell races every leg at its first track's scale (chosen, as before).

**What no test sees.** The session hook (`session/load.rs`) needs a GPU-built
race stage, so it has no automated coverage; a windowed walk through the front
end (Grid 1, Moa Therma White, Medium) logged `original AI: the campaign's
opponents fly the original driver, skill 2.90, level 1`, and it was that walk
that found the first version keyed on a resolved skill, which Grid 1's cell
does not author.

### Which AI flies (2026-10-13)

Until this project's own driver is solid, **every race with opponents flies the
recovered original driver**, not only a campaign launch (decision 2026-10-13). `oag_game::ai_choice` decides, once per race start, and the same
rule serves a windowed session, a direct `--race`, a `--screenshot` capture and
`--trace-out`:

| Race | Flies | Skill scale | Level (pack shuffle) |
| --- | --- | --- | --- |
| Campaign cell | the original | the cell's resolved `AI_ResolveSkillScale`, else the race's ambient value | the cell's rung (Easy 0, Medium 1, Hard 2) |
| 2048 campaign event with an `ai` block | the original | the event's `m_skillScale`, plus its two AI skills | the event's level |
| 2048 campaign event with none (Elimination) | this project's driver | - | - |
| Racebox with AI DRIVER on OPENANTIGRAV | this project's driver | - | - |
| Race box (the default), remix, direct `--race` | the original | the ambient value the load resolved | from `[ai] difficulty`: Novice 0, Skilled 1, Elite 1 (the default), Ace 2 |
| Time Trial, Speed Lap, Zone (no opponents) | nothing to fly | - | - |

**The level mapping outside the campaign is chosen, not measured.** The
original's level exists only as the campaign's three rungs; this project's four
named difficulties have no counterpart, so the ends map to the ends and the
default stays on Medium, the rung a campaign cell with none authored flies.

**The Racebox's AI DRIVER row picks the driver** (`[ai] driver`, `original` by
default, `openantigrav` for this project's own; decision 2026-12-22, which lifts
the earlier rule that the AI is never a player's choice, for the Racebox only).
Campaign events, the demo, LAN and online rooms keep the driver they have. The
row is left out of the page where there is nothing to choose: a mode with no
opponents, or a class this project's driver does not cover or the original's
tables do not name. A file that fails to read at load still falls back, below.
`oag-game --ai ours|original` is a developer's flag that wins over the row. A
replay carries which driver flew. Each race start logs which AI flies and why.

With this project's driver picked on 2048 and a craft of its own five teams,
**AI PROTOTYPES** (`[ai] prototypes`, `on` by default) lets one race in three
field one opponent as its own team's prototype
([2048's grid](2048-grid-field.md#prototype-opponents)). The row is left out of
the page wherever it would do nothing.

With the rows untouched a Racebox single race is tick for tick what it was
before them: state hashes at tick 1200, seed 7, match on Pulse (PSP and PS2),
Pure, HD, 2048 and Omega (2026-12-22).

**Each driver fires on its own law** ("Shooting at somebody" below,
[ADR-0110](../architecture/adr/0110-the-fire-law-follows-the-driver.md)), so a race
that falls back to this project's driver falls back to its fire law too.

**The fallback is unchanged.** `RaceSim::use_original_ai` keeps this project's
driver, with the reason logged, when the title and class have no tables that
read or the track has no closed lap. In a two-title race the tables and laws are the
craft's title's ([Pulse's craft on Pure's circuits](#pulses-craft-on-pures-circuits-fly-pulses-driver-2026-12-12)). The tables are read for every race of the
five titles (their `original_opponent` flag), whatever the mode.

**Measured when it became the default (2026-10-13): a parked player made the
original field fall on `13_Track`, and the repetition was this project's reset
pose.** Seven opponents, single race, VENOM, seed 1, 9,000 ticks, original
driver, the player **parked**. Respawns per circuit:
- `01`, `02`, `03`, `04`, `06`, `07`, `09`, `10`, `14` and `16_Track`: none;
- `05_Track`: 4 in total;
- `13_Track`: about 200 at first count (one slot 129), and 389 on the
  re-count below.

This project's driver, same runs: at most one respawn a track. **The
`13_Track` count was two mechanisms, and only the first is about the jump**
(see "The `13_Track` jump, flown tick by tick" below):
1. **A first fall, once per slot.** The leading opponent is held by the
   recovered formation law while the player sits on the grid (`held_thrust`
   47, the player 4,391 units behind). Held there it reaches the gap at about
   92 u/s, which this engine's airborne gravity does not carry across: it
   needs about 100 (see the next section). Six of seven slots fell once each
   in 9,000 ticks.
2. **A loop, 383 of the 389.** `Race::respawn` put the craft back at rest on
   the racing-line sample nearest its fall, which is over the gap, so it fell
   again 45 ticks later until the run ended. That pose was a confidence-40
   placeholder. The original's reset puts the craft on the oldest of its last
   seven grounded positions, which the disc keeps off the gap, and launches it
   ([reset-relocation.md](../ghidra/functions/psp-pulse-usa/reset-relocation.md)).
   Ported 2026-10-13 for `Reset` contacts and the airborne clock: **389
   respawns became 2**, both put back about 160 samples before the gap at
   about 73 u/s, and neither fell again.

So the formation throttle is not "the cause" of the respawns this section first
reported. It explains why a parked player's leader reaches the gap slower than
a racing field's, and so why one falls once.

Lane, corridor and steering are not involved: the craft is 1.4 to 2.6 units off
the line inside bounds of about 6.5 to 10 (the rail's own output was not
logged). **A racing player moves it:**
- an `--autopilot` player at its default skill gives zero respawns on
  `13_Track` in 12,000 ticks;
- the Skilled autopilot gives 62 (slot 3), and the Novice autopilot 113 (slots
  3 and 5).

Those counts are from before the reset port, so they are mostly the loop.
`05_Track`:
- with the Novice and Skilled autopilot, no respawns;
- with the default-skill one, one reset volume on lap 4 (slot 3, tick 7401,
  idx 290, grounded at 96);
- parked, 4 in 9,000 ticks (slot 7 at tick 1111, airborne at 190 over a long
  drop).

**The authored speed floor does not help here:** `unk_0x66` is authored only on
`06_Track` ([track.md](../formats/track.md)), and reads 253 (no floor) at every
sample of `13_Track`, `16_Track` and `05_Track`. **The original game's leader falls at
this jump too with the player parked**, measured below: the first fall is
faithful, and the loop was ours.

**The original's own field falls at the `13_Track` jump too (2026-10-13, PPSSPP).**
Pulse PSP USA, a fresh profile with the dev-unlock byte
([ppsspp-debugger.md](../reverse-engineering/ppsspp-debugger.md), `psp-drive.py menu
--single-race --unlock --track-down 18`), Single Race, VENOM, Platinum Rush White
(`13_Track`: the craft came up 5 units from `oag-trace track`'s row 1163, heading
dot +0.95, three laps, lap length 4,536, start offset 1,846), eight craft, the
player **parked on the grid, 8th, no button touched**. `scripts/psp-ai-track-log.py`
stops at `0x088568b0` (once per tick) and reads every craft's body position,
velocity, speed (`body+0x398`), the driver's thrust output (`driver+0x0c`),
progress and place: 5,865 to 8,642 rows per run, race clock 0.8 to 172 s;
`scripts/psp-ai-track-analyze.py` finds each craft's nearest spline row per row
and calls a pass of rows 19 to 49 a **fall** when the position then jumps more than
12 units within 3 s (the airborne reset). Entries after a craft's own `finished`
flag are dropped (the thrust law has a finished branch): 146 remain. The fresh
profile's `g_skill_level` is 0 (scale 0.9); runs at level 2 (written, then
`restart`) are the ones comparable with this project's default race (`skill 3.00`;
the scale was not re-read in these runs, the 2026-10-11 capture read 3.0 at level 2),
and the leaders' held thrust there is **47.1**, as in this engine. Two boots of
PPSSPP, five captures (a restart reseeds the field, a boot is the independent
sample the rubric wants; both boots read the same profile directory):

| Boot | Run | Skill level | Zone entries | Fell |
| --- | --- | --- | ---: | ---: |
| 1 | `lvl0-a` | 0 | 59 | 43 |
| 1 | `lvl2-a` | 2 | 23 | 3 |
| 1 | `lvl2-b` | 2 | 28 | 7 |
| 1 | `lvl2-rail` (to 32 s) | 2 | 9 | 2 |
| 2 | `lvl2-boot2` | 2 | 27 | 8 |

At level 0 slot 5 fell **13 times in a row** (t 26 to 71 s, entry 93-97, thrust
57.8, lane +5.3 to +8.1) and then cleared once its lane moved onto the pad, and
from lap 2 six of the seven, held at thrust 31.1, fell at entry 66-80 again and
again; level 0 was captured once (seen once).

**At level 2, the leaders' own first pass falls in three of four captures.** The
place-1 or place-2 craft at held thrust 47.1 fell on the first pass in
`lvl2-a` (97.7), `lvl2-rail` (94.9 and 92.6) and `lvl2-boot2` (92.9, 92.3 and 94.6,
all three place 1 or 2), and cleared on the pad in the others. **Of 39 pre-finish
entries at held thrust 47.x, 16 fell, at 89.6 to 103.6, which is this engine's
91 to 100 at `held_thrust` 47: the physics and the law agree.**

**The split is speed at the lip.** Falls enter the zone (speed at spline row 19)
at 66.0 to 103.6; clears at 101.8 and up (`body+0x398`), so the clearing speed
is about 102 to 104 and not a sharp edge (one fall at 214.6, thrust 100.5, not
analysed). Confidence **90** that the original's leader falls at this jump when
the formation law holds it down (two boots, both skill levels, every capture
shows it; a runtime trace on one binary); **75** for the clearing speed
(an overlap of 1.8 in a few points, one build).

**What lets a craft through is the speed pad before the jump.** `oag-trace pads`
pad 6 (speed-up, centre (-573.9, 15.8, 247.8), progress 2,675.8) sits on spline
row 3073, about 45 units before the zone, 6.5 units to the side the CSV's
`lat_x/y/z` calls negative. Of 146 crossings 48 were boosted (+12 to +61 speed
across it): all but two had a signed lateral offset of -9.8 to -1.9 (measured at
the pad's row from `oag-trace track`'s `line` and `lat`); **none of the 90 at
+2.6 or more boosted except two under a pickup (258 and 206 u/s)**, and one at
+1.2 did (+61). Two crossings at -3.9 and -1.3 gained nothing (the first at 254
u/s under a pickup). **At held thrust 47, all 20 entries that crossed the pad and were boosted
cleared (entry 135-151, four more at 235-269 under a pickup); of the 19 that did
not, 16 fell and 3 cleared (two under a pickup, one at +8.0 at 114.7).** A
craft's lateral offset is its lane: the values seen are steps of about 2.5 (-9.4,
-7.0, -4.6, -2.3, 0, +2.7, +5.3, +8.0, +10.6), and they move over a race. The jump
itself: a faller flies the arc, comes down at the gap's near edge at spline row 45
to 46 with its speed intact (90 to 100) and drops straight through (y 22 to -2),
and the airborne reset puts it back near row 2,950 (about (-388, 7, 241), 190
units before the pad). Until 2026-10-13 this engine put it back over the gap
instead (see the reset comparison below). Confidence 70 (the pad's edge
is inferred from crossings; the pad's box was not read).

**The rail does not do it.** `Ai_SnapToLane`'s `Body_SetPosition` call
(`0x088548dc`), 10,237 hits in the first 32 s of a level 2 run: the target is the
craft's own position to a median 0.031 units (99th percentile 0.32, maximum 0.75),
and the target's lateral equals the craft's to 0.1 at the pad and the jump. The
rail holds the lane; it neither lifts nor slows a craft there. Confidence 80
(one boot, one run).

**Reading for this engine.** The behaviour is the original's own: a craft held
below about 102 at the lip falls, and the original's leader, held at 47.1 by a
parked player, arrives at 90 to 100. What differed was how long it kept
falling. The original's loops end: 13 in a row at level 0; at level 2 at most 2
running before the finish, and a faller that drops places gets a higher
thrust (70 to 100, entry 104-124), which clears it. This engine's slot 3
looped 129 times because this engine's reset put it back over the gap. That
is fixed: see the reset comparison below.

**The pad, measured in this engine (2026-10-13).**
`the_pad_before_the_jump` (`crates/raceplay/tests/novice_jump_ground_truth.rs`)
covers the same parked-player field (seed 1, 9,000 ticks), every crossing of
row 3073:
- Pad 6's centre sits at lateral -6.42 from our line along our spline's
  `lateral`, the original's -6.5, so the two sign conventions agree.
- **Our pad test boosts an AI craft, in the original's band.** All 13
  crossings at -4.07 to -9.07 armed the pad and gained 25.8 to 36.1 u/s over
  the next 20 ticks; the original gained +12 to +61 across it.
- **None of the 16 at -0.01 to +9.16 did**; the original never boosted +2.6 or
  more.
- Our leaders' lanes move over the race as the original's do: slot 3 crossed
  at +2.49 on its first lap at 98.8 u/s, off the pad, and fell. No on-pad
  crossing fell.

So the pad half of the hypothesis above is closed: the pad, its band and an
opponent's boost all match. The setup differs in one more known place: this
engine's default race runs the pack shuffle at level 1, the original's
skill-scale-3.0 case at level 2. Tools: `scripts/psp-ai-track-log.py`,
`scripts/psp-ai-track-analyze.py`. No screenshot shows the leader at the jump:
the parked player's camera never frames it, and a player placed near row 3040
by `psp-drive.py place` (40 frames) saw a tunnel wall and sparks from passing
craft, never the gap.

**What the original does after a fall, and its flight (2026-10-13, same captures).**
*AI craft, 61 resets in the race captures.* A reset takes one or two ticks (0.017 to
0.034 s between the last and first logged tick); the craft reappears **on the
racing line** (z 240.7, y 7.3 to 7.4, grounded), x -372 to -395, line rows 2938 to
2953, i.e. 256 to 301 units (median 279) **before the pad and the jump, not in the
gap**, moving along the track at speed 66 to 70 (skill level 0) or 72.6 to 76.1
(level 2), vy about 0. The same craft's repeat resets land within 0.06 units of
one point whatever the fall row (38 to 61); different craft and laps differ by a
few units. It is not a pose the craft held earlier (the nearest earlier sample is
about 12 units away, passed 2.5 to 4.4 s before at 130 to 170 u/s), so the rule
is the crumb ring below.
Confidence 85 for the numbers; the rule is the crumb ring below. *The player in a Time Trial* (same mechanism, read live): the entity
(`craft+0x1c4`) keeps an 8-slot ring of position crumbs (`entity+0x380+i*0x40`,
position at `+0x30`, head `+0x780`, oldest `+0x784`, the latched speed `+0x78c`,
a no-crumb flag byte `+0xb51`), and a reset puts the craft **on the oldest crumb,
moved to the track-width midpoint and 5 up, moving along the line at
`50 + 0.25 * latched speed`**, one frame later (0.97 to 1.03 frames between
consecutive hits). **Natural drive-in falls, 5 of 5**
(`scripts/psp-fall-drive.py`: the craft steered at the racing line by a pure-pursuit
controller, throttle held only below a cap, the ring read every tick):

| Cap | Speed at the lip (row 17-18) | Fell from row | Latch | Speed after | 50 + 0.25 x latch |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 85 | 83.4 | 68 | 84.0 | 71.0 | 71.0 |
| 70 | 70.6 | 56 | 71.9 | 68.0 | 68.0 |
| 60 | 60.2 | 49 | 59.1 | 64.8 | 64.8 |
| 85, throttle off from row 3045 | 80.4 | 45 | 79.6 | 69.9 | 69.9 |
| 100 | 98.1 | 38 | 100.0 | 75.0 | 75.0 |

Every fall reappears at **(-388.6, 7.3, 240.8), line row 2949**, heading (-0.999,
0.036, -0.025): the oldest crumb (-388.1, 3.3, 240.4) lifted to the midpoint. The
ring just before each reset has head 4, oldest 5, flag 1, crumbs at rows 2935 to
3032 about 14 rows (20 units) apart: it is **frozen on the last 8 crumbs laid
before the no-crumb zone** (authored from row 3036 on `13_Track`), so the oldest is
always row 2949 whatever the craft's speed, and only the speed after the reset
varies, through the latch: the speed on the craft's last fully grounded frame,
at the ramp's top, as the store at `0x08841c2c` sits outside the push and its
flag gate ([reset-relocation.md](../ghidra/functions/psp-pulse-usa/reset-relocation.md);
the capture first read it as the speed at the last push, row 3032). It is **not the nearest sample to
the fall** and **not in the gap**: 280 to 300 units behind the fall. It is the same
point the AI craft returns to (slot 1 at x -388.1 to -389.2, row 2950; the others a
few units either side by lane and lap), and the AI numbers above fit the same law.
The Time Trial start pose is (-404.4, 3.8, -312.1) (row about 1250), and the ring
starts out holding it: a craft **teleported** into the gap before it has driven in
reappears there (rows 1257 to 1379, with a few teleported tests at row 2975 from
teleport-laid crumbs), which is why the teleported tests disagreed with the AI's
point; they are not the natural rule. Confidence 90 (five natural falls, the law
read from the executable first and every prediction held to 0.1 u/s; one boot).
*Flight* (clears, line rows 18 to 44): the ramp climbs about 6.6 degrees (vy about
0.115 of speed); liftoff at row 17 to 20; apex about 0.12 s later at row 27
(y 22.56 for an entry-93 faller; the road is at 20.4); vy then falls at
**-89 to -93 per second per second, steeper with speed (-89 at 109, -92 at 140,
-95.5 at 161)**, pooled mean -86.6; a faller at entry 98 is 4.2 below the line at
row 44 and one at 109 0.2 below (it clears). Confidence 60 (body vy between
consecutive ticks, ground-clamp transients near liftoff included, grounded
fraction not read).

**This engine against the original at this jump (2026-10-13, after the reset
port).**

| | the original | this engine |
| --- | --- | --- |
| leader held at thrust 47 falls with a parked player | yes, 16 of 39 entries | yes, slot 3 at 91.8 u/s |
| speed that clears at the lip | about 102-104 | about 100 (103.9 just clears, 91.8 falls) |
| air acceleration, clears, rows 18-44 | -89 to -93 u/s², confidence 60 | -95 - 0.25 * vy (`flight_gravity` 95) |
| no-crumb zone starts | row 3036 | line index 3036 (the disc's `flags` bit 0) |
| put back after a fall | row 2949 (natural falls), AI 2938-2953 | line index 2939 and 2950 |
| speed put back at | 50 + 0.25 * latch, exact on 9 of 9 | the same, to 1e-3 (73.6 from a 94.6 latch) |
| falls in a row | at most 2 at level 2 | 1 per slot, 2 in 9,000 ticks |
| pad 6 boosts an opponent at | lateral -9.8 to -1.9 | -9.07 to -4.07 (none at -0.01 or more) |

- **The first fall is faithful.** The original's own leader falls here: 63 of
  146 pre-finish entries over all its captures.
- **The respawn count was the reset pose, and it now matches.**
  `the_parked_field_is_put_back_where_the_original_puts_it` holds it there.
- **The air acceleration differs by 5-8 % near the apex**: -95 here against
  -89 to -93 there, at confidence 60. At a jump this close to the edge that is
  worth knowing, and it is **left open, not moved**. The register-level PSP
  reading puts the air on `flight_gravity` alone (above), and the original's
  number includes ground-clamp transients and no grounded fraction. A capture
  of `craft+0x2b0` with body `vy` over a whole flight is what would settle it.

### The autopilot flies the original's player driver (2026-10-19)

The request was for the autopilot to fly the original AI whatever the
opponents fly, and whether the original gives it a speed-up (it seems that the
autopilot can easily overtake AI opponents). The read is on
[ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md#the-players-own-driver-the-autopilot):

- **Who drives:** the original's own opponent driver, on the player's own
  record (`"autopilot input"`), with four player branches: the lane is `0` (the
  racing line), the throttle is a flat `100` (the thrust law runs only for an
  opponent or a finished racer), the rail is kept through contact, and the
  authority is already `1`. Confidence 88 to 90, instruction level, HD and Pure
  agreeing on the throttle.
- **The speed-up is the law, not a constant.** *Corrected 2026-10-19, below:
  there is one, on the engine rather than the driver: thrust x1.2 with no
  acceleration cap while the pickup runs.* There is no pace multiplier in the
  driver to port. The autopilot flies `100` where an opponent flies `AIThrust` at the
  player's place plus its formation term; that alone is why it pulls through a
  field holding formation around it. Nothing is added here.
- **An opponent holding the Autopilot never fires it** outside an Eliminator
  (fire index `0`, `g_weapon_ai_rate[0] = 0`); this port absorbs it, as before.
  In an Eliminator the index is `1` and Pulse's `WeaponAIstats.xml` authors the
  Autopilot row nonzero (`useAgainstPlayer 1.1`, `useAgainstAI 1.2`, `absorb 1`),
  so with no target the chance is `0.002 * 1.2 * 5 = 0.012` a decision after
  `0.8` s held: it can fire there, and what that does to a craft already flown
  by its driver is unread.
  So nothing changes for an opponent flying this project's driver: the
  original has no "AI under autopilot" behaviour to switch to. Flying it
  anyway was measured on 2026-10-19 and not wired (below).

**Built.** `oag_ai::original::Autopilot` is that driver; `RaceSim::autopilot_controls`
flies it on every title whose original tables read (Pulse, Pure, HD, 2048,
Omega), under `--ai ours` too, for every route that hands the player's craft to
a driver: the Autopilot pickup, `--autopilot`, a Disruptor's autopilot effects
and the craft past the finish (still capped by `finished_thrust`). Its rail
write is applied right before the player's step, as an opponent's is.
Chosen, not measured: the driver starts each stint warm (authority `1`,
smoothed speed current, ring on lane `0`, one discarded steering call), where
the original's is warm because it runs every tick; it draws from its own
generator. The handover from the pad is one tick, which matches the original
(the blend `craft+0x1d4` is only ever tested against zero, read 2026-10-19,
below). Pure's player lane `0` is inherited from Pulse.
**2048 and Omega: checked, differs.** Their player's driver steers with the
pilot assist's gains (airbrake gains `1`/`0`, a `1.73 |x|` lookahead floor and a
`libm` call, [2048](../ghidra/functions/vita-2048-eu-v104/ai-controls.md),
[Omega](../ghidra/functions/ps4-omega-eu/ai-controls.md)); that steering is not
read whole, so the opponents' controller flies it here.

Still this project's driver: a race whose title and class have no original
tables, `--autopilot-skill` and `--autopilot-pilot` (developer flags that tune
ours, logged), and the network bot (`SimRace::autopilot_wants`), whose restore of
the whole simulation every call would reset a driver kept outside the world.

Measured, Pulse PSP USA, VENOM, seed 1, the original field at level 1, slot 0
on `--autopilot` for the whole race, 15,000-tick cap
(`autopilot_original_ground_truth::sweep`). Shield is the player's at each lap
counter change and at the end of the run, both labelled:

| Circuit | Before: place, finish tick | After: place, finish tick | Shield per lap before -> after | Shield at end before -> after |
| --- | --- | --- | --- | --- |
| 01 | 3, 6453 | 5, 6477 | 84, 67, 31 -> 95, 80, 63 | 30.7 -> 63.0 |
| 02 | 4, 6909 | 8, not finished (wrecked on lap 3) | 63, 46, 46 -> 50, 29 | 46.1 -> 0.0 |
| 03 | 3, 7770 | 1, 7646 | 95, 69, 28 -> 71, 64, 34 | 28.4 -> 34.0 |
| 04 | 3, 7483 | 2, 7205 | 72, 72, 55 -> 90, 88, 73 | 55.4 -> 73.0 |
| 05 | 1, 6693 | 7, 6958 | 80, 72, 72 -> 70, 59, 41 | 72.0 -> 40.7 |
| 06 | 8, 7064 | 4, 6507 | 95, 95, 95 -> 80, 71, 71 | 95.0 -> 71.0 |
| 07 | 8, 9123 | 1, 6811 | 95, 95, 78 -> 95, 71, 41 | 78.1 -> 41.0 |
| 09 | 8, 8965 | 5, 8728 | 95, 62, 45 -> 95, 72, 57 | 44.6 -> 57.0 |
| 10 | 8, 7781 | 4, 7389 | 95, 79, 79 -> 95, 76, 61 | 78.5 -> 61.0 |
| 13 | 8, 7431 | 6, 6842 | 95, 95, 95 -> 72, 72, 44 | 95.0 -> 44.1 |
| 14 | 3, 8269 | 1, 8220 | 61, 61, 44 -> 75, 75, 45 | 43.6 -> 45.0 |
| 16 | 7, 7682 | 5, 7552 | 75, 55, 39 -> 65, 65, 12 | 38.6 -> 12.1 |

Nine of the eleven circuits both runs finish come home sooner, `07_Track` by
38 s. No respawn either side. The craft now runs in the pack instead of behind
it and takes more weapon fire. With weapons off (`OAG_SWEEP_NO_WEAPONS`; damage
stays on, it follows the mode, `RaceSim::damage_rules`) all twelve finish with no
rescue (`the_original_autopilot_finishes_every_pulse_circuit_without_a_rescue`),
the shield ends at 95 on eleven of them and 91.1 on `05_Track`, and `02_Track`
places 3rd at tick 6801: the 95 points `02_Track` lost with weapons on were
weapon hits, not walls.

### The Autopilot's rail is the opponents', and its pace is the engine's (2026-10-19)

The question: does the autopilot still hit walls in the original,
or does it not, perhaps because it snaps harder to the spline? The evidence is on
[autopilot.md](../ghidra/functions/psp-pulse-usa/autopilot.md#what-the-running-bit-does-to-the-craft-2026-10-19-autopilot-rail).

**No harder snap.** `Ai_SnapToLane` has no player-only gain, clamp or hard snap.
The only player branch keeps the rail through contact, and that was already
ported. The original's autopilot touches walls too: 16 wall-contact frames in
3 episodes over two and a half laps of de Konstruct Black (VENOM), measured
live in PPSSPP. Its lateral offset from the lane point is about the same as
ours (p50 0.2, p95 1.0-1.3 against ours 0.1, 0.5-0.6).

**What was missing was pace.** While the pickup's running bit `0x800` is set,
the local player's status update sets two engine bits on the craft
(`craft+0x1c0 = 0xd`, read live every frame):
- `0x8`: no acceleration cap;
- `0x4`: `craft+0x2a0 = 1.2` multiplies thrust.

A finished player gets `0x8` alone. Opponents never get either. The rail's
strength rises with speed (`a = clamp((|v| - 50) / 100)`, `f = 0.7 * blend^2`),
so the faster craft also holds the line harder. That is the "snap" a player
feels.

**Built** as `oag_physics::engine::EngineFlags`, set by
`RaceSim::autopilot_engine_flags` for a person's craft. The pickup and
`--autopilot` set both bits. Past the line only the uncapped bit is set. A
Disruptor's autopilot effect sets neither, because it never sets the running
bit. Chosen, not measured: past the line the original keeps `0x4` as the last
racing frame left it; ours takes it from whether the autopilot still flies.

**Per title.** Pulse is measured. HD, Pure, 2048 and Omega are inherited from
Pulse: in HD the `"%1.2f"` timer string's only TOC reference resolves into
`libm`, and its player-status function was not found within this lane.

Measured, Pulse PSP USA, seed 1, weapons off, slot 0 on `--autopilot` for the
whole race (`autopilot_original_ground_truth::wall_sweep`). The original column
is PPSSPP, armed 60 frames after GO, means taken from frame 300 on:

| Circuit, class | Original: speed, blend, wall frames | Ours before: speed, blend, wall ticks (episodes) | Ours after: speed, blend, wall ticks (episodes) |
| --- | --- | --- | --- |
| Talon's Junction White (`16`), VENOM | 139.6, 0.87, 0 | 129.4, 0.78, 0 (0) | 140.7, 0.88, 0 (0) |
| de Konstruct Black (`05`), VENOM | 132.1, 0.82, 16 in 3 (partial race) | 121.6, 0.71, 16 (2) | 134.8, 0.83, 12 (6) |
| Fort Gale Black (`14`), PHANTOM | 211.0, 0.88, 0, finished | finished, 0 rescues | 207.8, 0.77, 0, **5 rescues** |

The VENOM rows match the original within about 2 %. Every other circuit at
VENOM and PHANTOM had 0 wall ticks both before and after, except PHANTOM
`16_Track` (1 tick before, 0 after). Shield was 95 at every lap end and at the
end of the run on all of them, except:

| Circuit, class | Shield at each lap end, after | Shield at the end, after |
| --- | --- | --- |
| `05`, VENOM | 95.0, 93.1, 90.5 | 90.5 |
| `06`, PHANTOM | 87.4, 87.4, 79.8, 79.8, 72.2 | 72.2 |
| `13`, PHANTOM | 95.0, 95.0, 87.4, 79.8, 79.8 | 79.8 |
| `14`, PHANTOM | 87.4, 87.4, 79.8, 72.2, 64.6 | 64.6 |

**Open: Fort Gale Black at PHANTOM goes from 0 rescues to 5 with the port,
while the original has 0.** Matched by position, the original against ours:
- on the ground, speed and inputs agree within about 3 %;
- both leave the crest at (-434, 115, 747) at 181;
- in the air the original steers left (-10 to -43), turns with the track, slows
  to 144 and lands on the ramp at about (-233, 109, 609);
- ours steers right (+6 to +44), holds about 162, overshoots, and falls off
  every lap.

So the difference is our driver's airborne steering (`Ai_ComputeControls`
with its height term), which has no live leg. No class gate or tuning was added
to hide it.

**The inherited titles, before and after the port** (same sweep, weapons off,
whole race, seed 1). At the time HD and Pure ran Pulse's law unread; both executables have since been read, and both carry the same law (below):

| Title, circuit, class | Before: rescues, wall ticks (episodes), end shield | After |
| --- | --- | --- |
| HD 12_sol_2, VENOM / PHANTOM | 0, 0, 95.0 / 0, 0, 95.0 | 0, 0, 95.0 / 0, 0, 95.0 |
| HD talons_junction, VENOM / PHANTOM | 0, 0, 95.0 / 0, 0, 95.0 | 0, 0, 95.0 / 0, 0, 95.0 |
| HD 05_ubermall, VENOM | 0, 0, 95.0 | 0, 0, 95.0 |
| **HD 05_ubermall, PHANTOM** | 1, 5 (3), 78.3 | **2, 143 (27), 6.3** |
| HD amphiseum, VENOM / PHANTOM | 0, 0, 95.0 / 0, 2 (2), 94.1 | 0, 0, 95.0 / 0, 0, 95.0 |
| Pure 01_Vineta_K, VENOM / PHANTOM | 0, 0, 100.0 / 0, 0, 44.0 | 0, 0, 92.0 / 0, 0, 68.0 |

Mean speed rises about 9 % at VENOM (127 to 139 on HD) and 8 to 12 % at
PHANTOM. **HD's Ubermall at PHANTOM is open, beside Fort Gale Black:** its
autopilot scrapes 27 times and ends a race on 6.3 shield.

### Every title carries the same engine law; Ubermall is the airborne steering (2026-10-19, `hd-autopilot-law`)

HD's own law is read and measured
([ps3-hdfury-eu/autopilot.md](../ghidra/functions/ps3-hdfury-eu/autopilot.md)):
`PlayerStatus_Update` (`0x000cb928`) lifts the cap and writes `1.2`, and the
running original read `craft+0x264 = 0xd` and `craft+0x2f0 = 1.2` for the whole of
two RPCS3 races (Ubermall forward, PHANTOM). Confidence 95. Pure, Omega and 2048
carry the same code at their own offsets. The law is now a `Title` axis,
`oag_title::autopilot_engine::AutopilotEngine`, `Origin::Measured` on all five
titles. That moved nothing: the ten cells above rerun byte-identical. **So HD's
own law cannot close Ubermall: it is the law that was already running.**

Shield, labelled, before and after the port (unchanged by the axis):

| HD 05_ubermall, PHANTOM | Shield at each lap end | Shield at end of run |
| --- | --- | --- |
| Before the port | 80.75, 80.75, 78.3, 78.3, 78.3 | 78.3 |
| After (port, and the axis) | 79.7, 78.2, 54.0, 30.0, 6.3 | 6.3 |
| The original (RPCS3, its own scale, starts at 140) | not split per lap | 134.5 (140.0 at GO, about a dozen one-frame scrapes); 1st, 2:21.36 |

Every other HD cell ends every lap on 95.0 after; Pure Vineta K ends VENOM
92, 92, 92 (end 92.0) and PHANTOM 100, 92, 92, 68, 68 (end 68.0).

**The cause is Ubermall's long jump**, x `-216` to `-600`, about 2.5 s airborne.
Matched by position against the original:
- in the air the original holds its steer near zero to x `-400`, then ramps
  smoothly right (`+43..+57` at `-450`, `+81..+85` at `-500`), uses no airbrake,
  and lands on the line (z `334-338`). Ours steers `+65..+100` right with the
  right airbrake at `-370..-415`, swings left (`-32..-53`) at `-450`, then right
  again, and drifts to z `317`, 17 units off. That is a weave (phase or
  damping), not a plain sign flip. The ground steer agrees in sign (correlation
  `0.76` over 2,375 positions);
- ours also peaks higher (y `117` against `112`) from the same entry speed;
- neither is the team: the sweep flies `assegai`, the original raced Feisar,
  and ours on Feisar peaks and weaves the same (3 rescues, 211 wall ticks, end
  shield 27.3).

With the engine bits off ours already drifts 17 units here and takes a rescue
on lap 1. The bits only move the drift into the wall at height. Split (rescues,
wall ticks (episodes), end shield):
- none: `1, 5 (3), 78.3`;
- cap lift alone: `0, 7 (3), 91.6`;
- `1.2` alone: `1, 78 (10), 43.9`;
- both: `2, 143 (27), 6.3`.

This is Fort Gale Black's crest gap on a second title: our driver's airborne
steering. No tuning was added. Next address: HD's `AI_ComputeControls`
(`0x00100658`) air term and `Ai_ComputePitch` (`0x000fe510`) on this jump's
airborne frames; `scripts/rpcs3-hd-autopilot.py` logs the original's controls
there.

**The opponent stint, re-run with the port** (`opponent_autopilot_sweep`, Ace,
8 seeds, 64 forks a cell, as before). The engine bits are the local player's
alone, so an opponent's stint law does not change. What moves is the field the
forks start from, because the player's autopilot is now faster. PHANTOM's extra
wall hits do not shrink: B touches walls more than A on 14 of 16 cells (13
before), and HD's B rescues are 6 (8 before). VENOM: B touches more on 3 of 16
cells (4 before), and HD has no B rescues before or after. So the decision left
for `opponent-autopilot-wire` stands as it was.

| Cell, PHANTOM Ace | B faster, before -> after | Median gain s, before -> after | Walls A -> B, before | Walls A -> B, after | Rescues A -> B, before | Rescues A -> B, after |
| --- | --- | --- | --- | --- | --- | --- |
| HD 12_sol_2 | 59 -> 61 | +0.95 -> +0.96 | 73 -> 375 | 103 -> 483 | 0 -> 2 | 0 -> 2 |
| HD talons_junction | 53 -> 52 | +0.75 -> +0.53 | 275 -> 222 | 262 -> 153 | 0 -> 0 | 0 -> 0 |
| HD 05_ubermall | 47 -> 49 | +0.87 -> +0.74 | 85 -> 124 | 59 -> 254 | 0 -> 2 | 0 -> 0 |
| HD amphiseum | 55 -> 54 | +0.35 -> +0.38 | 213 -> 312 | 111 -> 261 | 0 -> 4 | 0 -> 4 |
| Pulse 01 | 62 -> 58 | +0.76 -> +0.54 | 122 -> 172 | 153 -> 195 | 3 -> 0 | 3 -> 0 |
| Pulse 02 | 51 -> 41 | +0.41 -> +0.15 | 79 -> 235 | 41 -> 565 | 0 -> 0 | 0 -> 0 |
| Pulse 03 | 54 -> 53 | +0.79 -> +0.81 | 130 -> 185 | 117 -> 158 | 0 -> 0 | 0 -> 0 |
| Pulse 04 | 49 -> 48 | +0.28 -> +0.47 | 146 -> 214 | 184 -> 287 | 3 -> 2 | 1 -> 0 |
| Pulse 05 | 45 -> 38 | +0.25 -> +0.15 | 54 -> 184 | 80 -> 227 | 3 -> 2 | 4 -> 2 |
| Pulse 06 | 51 -> 48 | +0.41 -> +0.51 | 283 -> 456 | 285 -> 673 | 0 -> 1 | 0 -> 0 |
| Pulse 07 | 64 -> 64 | +3.20 -> +3.37 | 205 -> 597 | 282 -> 660 | 1 -> 1 | 0 -> 2 |
| Pulse 09 | 54 -> 45 | +0.26 -> +0.17 | 190 -> 261 | 226 -> 277 | 0 -> 0 | 0 -> 0 |
| Pulse 10 | 63 -> 59 | +1.41 -> +1.09 | 354 -> 261 | 167 -> 262 | 0 -> 0 | 0 -> 0 |
| Pulse 13 | 64 -> 63 | +1.20 -> +1.19 | 150 -> 253 | 179 -> 330 | 0 -> 0 | 0 -> 0 |
| Pulse 14 | 57 -> 55 | +0.91 -> +1.07 | 736 -> 270 | 600 -> 207 | 0 -> 0 | 0 -> 0 |
| Pulse 16 | 51 -> 49 | +0.55 -> +0.58 | 241 -> 350 | 137 -> 379 | 0 -> 0 | 0 -> 0 |

### The autopilot's airborne steering is the original's (2026-10-19)

Lane `autopilot-crest-steering`. The two sections above put Fort Gale Black's
crest and Ubermall's long jump down to "our driver's airborne steering". **The
controller is the original's, verified frame by frame in the air, and the samples
it reads agree within a few units of steer on the main ring.** The gap is the
craft's state, which the driver only reacts to. Confidence 92 for the controller,
75 for the samples (checked by a mimic, not this engine's code).
Evidence: [psp-pulse-usa/ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md#the-airborne-driver-replayed-live-2026-10-19).

- **Static.** Pulse's `Ai_ComputeControls` has no airborne branch beyond the
  height fraction: no grounded gate, no held or rate-limited steer, no other
  lane. `Ai_ComputePitch` is the ported law; its height and distance terms are
  computed and never used on Pulse. HD's `AI_ComputeControls` (`0x00100658`) has
  the same air term ([ps3-hdfury-eu/ai-controls.md](../ghidra/functions/ps3-hdfury-eu/ai-controls.md)).
- **Live, open loop (Pulse, PPSSPP, Fort Gale Black, PHANTOM, the player's
  Autopilot).** The original's own state goes through `oag_ai::original::steer`
  and `pitch` (`scripts/psp-autopilot-air.py`, `crates/ai/tests/air_replay.rs`).
  Steer: \|diff\| p99 1.36 on 1,649 frames (1.03 on 248 airborne frames).
  Pitch: identical on 234 of 234 airborne frames. This uses the original's own
  track samples. Ours (the own-sample projection and the lookahead walk) were
  checked separately by a mimic on the main ring: the target's across error is
  p50 0.20 units (1.4 steer units) and 0.07 to 0.30 on the first jump's ramp.
- **HD, live (`scripts/rpcs3-hd-autopilot.py`'s Ubermall capture).** The
  original holds pitch at `-100` across the jump from x `-243` and swings to
  `+100` for the landing. Ours does the same from x `-240`. No HD replay was run
  (the capture holds no orientation).

**Where ours actually leaves the original:**

| | Pulse Fort Gale Black, first jump (x `-536`) | HD Ubermall, long jump |
| --- | --- | --- |
| Launch | ours `vy` 75.5 against 67 at the same speed (about 227) and place; on the ramp the original steers `-98` where ours steers `-20` | similar: `vy` 89.5 against 86.9 |
| Air | both fall at about `-137` | ours falls about 20 units/s² less: `-98 - 0.46 vy` against `-117 - 0.51 vy`, peak y 117.7 against 112.6 |
| Then | ours lands 30 units later and 15 slower, reaches the crest steering `-100` with the airbrake against the original's `-13`, and the crest fall follows | ours flies longer; the cross-track term fades with height (`air` reaches `1.0`), and the steer swings right, left, right |

Our air forces on HD (instrumented, not committed): gravity `-115`, engine `+7`
to `+17` (the nose is up), drag, vertical damping `+2` to `+8`, lateral grip
about `0`. **Next address: the craft physics, not the driver.**
- Pulse: the ramp before x `-536`. Run a single-step residual seeded from the
  original's per-frame state; `scripts/psp-autopilot-air.py` logs it.
- HD: air vertical acceleration. It needs an RPCS3 capture with orientation.
- Both titles also carry an unported pitch-input gate and an in-air
  `<Misc weight_distribution>` torque (Pulse `Ship_UpdatePitch` `0x08848d08`,
  HD `Craft_UpdatePitch` `0x000f0980`); whether that is the cause is not shown.

Nothing changed in `oag-ai`, so the sweep numbers above stand. Re-measured on
this lane's tree, weapons off, seed 1:
- Fort Gale Black PHANTOM on `assegai`: 5 rescues, shield at each lap end
  87.4, 87.4, 79.8, 72.2, 64.6, at end of run 64.6;
- the same on Feisar: 4 rescues, 100, 92, 84, 76, 68, end 68.0;
- HD Ubermall PHANTOM: 2 rescues, 143 wall ticks, lap ends 79.7, 78.2, 54.0,
  30.0, 6.3, end 6.3.

### An opponent's Autopilot, per class and difficulty (2026-10-20)

**An opponent on this project's driver that holds an Autopilot flies the
original's player driver for the pickup's `time` at VECTOR (Pure), VENOM and
FLASH at every difficulty, at RAPIER at Skilled and Elite only, and absorbs it
at PHANTOM and SUPERPHANTOM at every difficulty.** Chosen, not measured, no
confidence score: the original's own field never fires one outside an
Eliminator (below), so this is a rule of ours, applied per class and
difficulty from the measurement of this engine below (2026-10-19: fire it if
autopilot helps them or speeds them up; 2026-10-20: Ace and Elite
absorb if they are better without it). Against the class-only rule
before it (next section), the one change is **RAPIER Skilled and Elite turning
on**. The rule is title data, `oag_title::opponent_autopilot::BY_CLASS_AND_DIFFICULTY`
on all five titles (`RaceDefaults::opponent_autopilot`, every switch
`Origin::Chosen`), read at load at the race's class and difficulty;
`RaceSim::set_opponent_autopilot` still overrides it. The original-AI field (the
campaign) keeps the absorb.

**The difficulty is the race's own** `oag_ai::Difficulty` by name (`novice`,
`skilled`, `elite`, `ace`), the same four levels on every title, and the
switch keys on it: the race box's `AI DIFFICULTY` row (`assets/ui/menu.toml`,
setting `ai.difficulty`) offers all four by these names, Elite the default. A
title's own `Easy`/`Medium`/`Hard` exist only as campaign rungs and reach only
the original's pack shuffle (`oag_ai::Difficulty::level`: Novice easy,
Skilled and Elite medium, Ace hard, chosen).

**One later change this sweep does not cover (2026-10-26, `autopilot-wire`):** a craft
whose Autopilot runs is no longer granted a pickup from a weapon pad
(`Weapons::autopilot_pad_grants`, [autopilot.md](../ghidra/functions/psp-pulse-usa/autopilot.md#absorb-cancels-it-fire-does-not-and-no-corner-holds-it-2026-10-26-autopilot-re)),
and that includes an opponent on this rule. The cells below were measured with
grants mid-stint; they were not re-run, and the change only removes pickups an
opponent could have picked up while the driver flew it.

**Method** as in the next section: `opponent_autopilot_sweep`, paired forks
every 600 ticks from tick 900, 8 seeds of 8 forks, each cell at the five
`perturb::GATE` scales, so a cell is five runs of 64 forks. Every cell was
re-run on one tree (`5bd951eb7`, after the Zone route re-commit changed the
original's driver): every class a title offers at all four levels, Pulse
(4 classes, 12 circuits) and HD (4 classes, 4 circuits), Pure (5 classes),
Omega and 2048 (5 classes each, default circuit): 316 cells, of which the
4 Omega SUPERPHANTOM cells cannot load (below), so 312 cells of five runs.

```sh
OAG_SWEEP=1 OAG_SWEEP_GATE=1 OAG_SWEEP_SEEDS=8 OAG_REQUIRE_GAME_DATA=1 \
    OAG_SWEEP_CLASS=RAPIER OAG_SWEEP_DIFFICULTY=skilled OAG_SWEEP_TRACK=03_ \
    cargo nextest run -p oag-raceplay --run-ignored all opponent_autopilot_sweep::pulse --no-capture
```

**The rule that decides a cell** (chosen, written before any cell finished,
applied to every cell the same way). A cell is one class at one level, pooled
over every circuit of every title that offers the class; each circuit's
numbers are the median of its five runs. It flies when all hold:

1. walls not up: the circuits' median wall ticks summed, B no more than A;
2. rescues not up: the circuits' median rescues summed, B no more than A,
   **and** no circuit whose absorb had a median of no rescue has one when it
   flies;
3. lap not slower: the circuits' median gain (seconds over the window)
   summed is positive.

It assumes the field is racing: every run of a cell must carry all 64 forks
(a fork is skipped when the triggered craft is not racing). This precondition
was added after the sweep, on SUPERPHANTOM's short runs, and changes no other
cell's verdict. Every cell passes
that except SUPERPHANTOM on 2048, which carries 44 to 64 a run with a window
of 44 to 662 units against PHANTOM's 1,300 there: the field does not race at
SUPERPHANTOM on 2048, so it is not judged and stays absorbing. Omega's
handling (`hdships/ag_systems/handlingstats.xml`) authors no SUPERPHANTOM
class, so a race there cannot load at it.

This replaces the rule of the next section (run sums for rescues, one rescue
from zero tolerated on a circuit, a positive median on all but one circuit):
medians throughout and none from zero. RAPIER Novice fails under both on the
same circuit, Pulse `03_Track` (rescues 0 -> 4 over the five runs, median
0 -> 1). Tolerating one rescue from zero on one circuit would turn it on; that
is an open call, not this measurement's.

| Class, level | Circuits | Gain, s summed (circuits not faster) | Walls A -> B, summed medians (circuits up) | Rescues A -> B, summed medians | Circuits rescued from zero | Rescues A -> B, all runs | Shield a stint: A / A with the absorb / B | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| VECTOR Novice | 1 | +1.56 (0) | 17 -> 0 (0) | 0 -> 0 | 0 | 0 -> 0 | -1.0 / +11.0 / -1.0 | flies |
| VECTOR Skilled | 1 | +0.96 (0) | 86 -> 40 (0) | 0 -> 0 | 0 | 0 -> 0 | -1.5 / +10.5 / -2.3 | flies |
| VECTOR Elite | 1 | +0.91 (0) | 65 -> 44 (0) | 0 -> 0 | 0 | 0 -> 0 | -2.2 / +9.8 / -2.6 | flies |
| VECTOR Ace | 1 | +0.44 (0) | 103 -> 38 (0) | 0 -> 0 | 0 | 1 -> 0 | -2.1 / +9.9 / -2.4 | flies |
| VENOM Novice | 19 | +19.18 (0) | 10869 -> 4074 (1) | 0 -> 0 | 0 | 9 -> 2 | -1.7 / +17.9 / -1.1 | flies |
| VENOM Skilled | 19 | +10.81 (0) | 2254 -> 1153 (2) | 0 -> 0 | 0 | 11 -> 7 | -1.8 / +17.8 / -1.9 | flies |
| VENOM Elite | 19 | +6.17 (1) | 1551 -> 1120 (4) | 1 -> 1 | 0 | 7 -> 4 | -1.4 / +18.2 / -1.7 | flies |
| VENOM Ace | 19 | +4.70 (0) | 1552 -> 1265 (3) | 3 -> 2 | 0 | 22 -> 12 | -1.9 / +17.7 / -1.8 | flies |
| FLASH Novice | 19 | +29.75 (0) | 14200 -> 4580 (1) | 7 -> 3 | 0 | 40 -> 17 | -2.0 / +17.6 / -1.1 | flies |
| FLASH Skilled | 19 | +14.75 (0) | 4229 -> 1817 (4) | 12 -> 5 | 0 | 61 -> 32 | -1.6 / +17.9 / -2.0 | flies |
| FLASH Elite | 19 | +7.53 (1) | 1807 -> 1428 (3) | 1 -> 0 | 0 | 13 -> 4 | -1.4 / +18.1 / -1.7 | flies |
| FLASH Ace | 19 | +5.16 (1) | 2114 -> 1782 (6) | 3 -> 1 | 0 | 21 -> 6 | -1.8 / +17.8 / -1.9 | flies |
| RAPIER Novice | 19 | +39.61 (0) | 17966 -> 7598 (1) | 1 -> 1 | 1 | 23 -> 7 | -2.4 / +17.2 / -1.5 | fails, flies (decision) |
| RAPIER Skilled | 19 | +21.07 (0) | 4450 -> 3411 (7) | 2 -> 0 | 0 | 14 -> 5 | -1.5 / +18.0 / -1.9 | flies |
| RAPIER Elite | 19 | +15.23 (0) | 3280 -> 2966 (7) | 3 -> 2 | 0 | 22 -> 12 | -1.7 / +17.9 / -2.0 | flies |
| RAPIER Ace | 19 | +9.50 (0) | 3321 -> 4407 (10) | 4 -> 3 | 1 | 26 -> 20 | -1.6 / +18.0 / -1.9 | absorbs |
| PHANTOM Novice | 19 | +53.97 (0) | 17375 -> 9384 (5) | 48 -> 9 | 3 | 263 -> 56 | -2.4 / +17.2 / -1.8 | absorbs |
| PHANTOM Skilled | 19 | +32.76 (0) | 4808 -> 4690 (8) | 5 -> 4 | 2 | 28 -> 26 | -1.5 / +18.1 / -2.0 | absorbs |
| PHANTOM Elite | 19 | +21.27 (0) | 3072 -> 4627 (13) | 6 -> 5 | 0 | 38 -> 35 | -1.9 / +17.7 / -2.2 | absorbs |
| PHANTOM Ace | 19 | +13.88 (0) | 3530 -> 6541 (15) | 8 -> 6 | 2 | 41 -> 28 | -1.6 / +18.0 / -2.4 | absorbs |
| SUPERPHANTOM Novice | 1 | +5.30 (0) | 5722 -> 3974 (0) | 0 -> 0 | 0 | 1 -> 2 | -9.2 / +10.8 / -5.8 | flies |
| SUPERPHANTOM Skilled | 1 | +0.00 (1) | 5120 -> 4937 (0) | 12 -> 3 | 0 | 62 -> 15 | -9.5 / +10.5 / -9.2 | absorbs |
| SUPERPHANTOM Elite | 1 | +0.00 (1) | 6377 -> 5826 (0) | 22 -> 7 | 0 | 118 -> 28 | -11.2 / +8.8 / -9.1 | absorbs |
| SUPERPHANTOM Ace | 1 | +1.82 (0) | 5550 -> 5216 (0) | 42 -> 12 | 0 | 201 -> 61 | -5.9 / +14.1 / -3.3 | flies |

- **VECTOR, VENOM, FLASH: on at every level.** Faster in total at every level;
  walls and rescues fall in total at every level.
- **RAPIER: on at Novice, Skilled and Elite, off at Ace.** Novice is the
  cleanest in total (walls 17,966 -> 7,598, rescues 23 -> 7 over every run)
  but Pulse `03_Track` gets a rescue its absorb never had, so it fails the
  rule; it flies anyway, a choice of 2026-10-20, chosen. Ace raises walls
  (3,321 -> 4,407; up on 10 of 19 circuits, HD `12_sol_2` 217 -> 513, Pulse
  07 214 -> 740, 02 175 -> 471) and rescues 2048 from zero (median 0 -> 1,
  0 -> 4 over the runs). Skilled and Elite pass in total, with walls up on 7
  circuits each (Elite: Pulse 02 144 -> 363, 07 289 -> 562, HD amphiseum
  93 -> 166), carried by HD (Elite 735 -> 398) while Pulse is flat
  (2,246 -> 2,273) and Omega and 2048 rise a little (58 -> 72, 54 -> 57).
- **PHANTOM: off at every level.** Novice and Skilled rescue circuits from
  zero (3 and 2), Elite and Ace raise walls on 13 and 15 of 19 circuits.
- **SUPERPHANTOM: not judged** (above); 2048 only.
- Shield is a cost by construction: B forgoes the absorb, about 18 a stint
  (10 on Pure, 11 on 2048 SUPERPHANTOM).

The rule on each title alone, given for the record and not used to split the
switch (Pure, Omega and 2048 are one circuit each). Where it disagrees with
the pooled verdict:

- it would **absorb** at VENOM Novice on Pure (walls 63 -> 78); VENOM Skilled
  and Elite, FLASH Skilled, Elite and Ace on 2048 (walls 0 -> 1, 0 -> 1,
  5 -> 6, 6 -> 21, 10 -> 12); FLASH Ace on Pulse (1,479 -> 1,486); RAPIER
  Skilled on 2048 and Omega (30 -> 73, 60 -> 67) and RAPIER Elite on 2048,
  Omega and Pulse (54 -> 57, 58 -> 72, 2,246 -> 2,273);
- it would **fly** RAPIER Novice on HD, Omega and 2048, RAPIER Ace on Pure,
  and PHANTOM on Omega (Novice, Skilled, Elite) and Pure (Skilled, Elite).

**2048 and Omega agree with each other** on the cells that changed: alone,
both would absorb RAPIER Skilled and Elite (walls up a little on their one
circuit), and both fly it under the pooled rule. Checked, differs from the
pooled verdict; the switch stays one rule for every title, and a per-title
split is open.

| Class, level | Title | Circuits | Gain, s summed | Walls A -> B, medians summed | Rescues A -> B, medians summed | Circuits rescued from zero | The rule on this title alone |
| --- | --- | --- | --- | --- | --- | --- | --- |
| VECTOR Novice | Pure | 1 | +1.56 | 17 -> 0 | 0 -> 0 | 0 | flies |
| VECTOR Skilled | Pure | 1 | +0.96 | 86 -> 40 | 0 -> 0 | 0 | flies |
| VECTOR Elite | Pure | 1 | +0.91 | 65 -> 44 | 0 -> 0 | 0 | flies |
| VECTOR Ace | Pure | 1 | +0.44 | 103 -> 38 | 0 -> 0 | 0 | flies |
| VENOM Novice | 2048 | 1 | +0.66 | 21 -> 9 | 0 -> 0 | 0 | flies |
| VENOM Novice | HD | 4 | +3.45 | 1467 -> 803 | 0 -> 0 | 0 | flies |
| VENOM Novice | Omega | 1 | +0.70 | 437 -> 281 | 0 -> 0 | 0 | flies |
| VENOM Novice | Pulse | 12 | +12.40 | 8881 -> 2903 | 0 -> 0 | 0 | flies |
| VENOM Novice | Pure | 1 | +1.97 | 63 -> 78 | 0 -> 0 | 0 | absorbs |
| VENOM Skilled | 2048 | 1 | +0.31 | 0 -> 1 | 0 -> 0 | 0 | absorbs |
| VENOM Skilled | HD | 4 | +1.62 | 525 -> 375 | 0 -> 0 | 0 | flies |
| VENOM Skilled | Omega | 1 | +0.41 | 37 -> 3 | 0 -> 0 | 0 | flies |
| VENOM Skilled | Pulse | 12 | +7.01 | 1572 -> 714 | 0 -> 0 | 0 | flies |
| VENOM Skilled | Pure | 1 | +1.46 | 120 -> 60 | 0 -> 0 | 0 | flies |
| VENOM Elite | 2048 | 1 | +0.10 | 0 -> 1 | 0 -> 0 | 0 | absorbs |
| VENOM Elite | HD | 4 | +1.10 | 382 -> 154 | 0 -> 0 | 0 | flies |
| VENOM Elite | Omega | 1 | +0.32 | 83 -> 9 | 0 -> 0 | 0 | flies |
| VENOM Elite | Pulse | 12 | +3.64 | 958 -> 866 | 1 -> 1 | 0 | flies |
| VENOM Elite | Pure | 1 | +1.01 | 128 -> 90 | 0 -> 0 | 0 | flies |
| VENOM Ace | 2048 | 1 | +0.08 | 3 -> 2 | 0 -> 0 | 0 | flies |
| VENOM Ace | HD | 4 | +0.91 | 337 -> 141 | 0 -> 0 | 0 | flies |
| VENOM Ace | Omega | 1 | +0.27 | 49 -> 19 | 0 -> 0 | 0 | flies |
| VENOM Ace | Pulse | 12 | +2.53 | 1038 -> 1006 | 3 -> 2 | 0 | flies |
| VENOM Ace | Pure | 1 | +0.91 | 125 -> 97 | 0 -> 0 | 0 | flies |
| FLASH Novice | 2048 | 1 | +0.68 | 62 -> 18 | 0 -> 0 | 0 | flies |
| FLASH Novice | HD | 4 | +5.53 | 1784 -> 672 | 0 -> 0 | 0 | flies |
| FLASH Novice | Omega | 1 | +1.13 | 431 -> 129 | 0 -> 0 | 0 | flies |
| FLASH Novice | Pulse | 12 | +20.00 | 11838 -> 3681 | 7 -> 3 | 0 | flies |
| FLASH Novice | Pure | 1 | +2.41 | 85 -> 80 | 0 -> 0 | 0 | flies |
| FLASH Skilled | 2048 | 1 | +0.32 | 5 -> 6 | 0 -> 0 | 0 | absorbs |
| FLASH Skilled | HD | 4 | +2.34 | 279 -> 223 | 0 -> 0 | 0 | flies |
| FLASH Skilled | Omega | 1 | +0.51 | 128 -> 40 | 0 -> 0 | 0 | flies |
| FLASH Skilled | Pulse | 12 | +9.81 | 3583 -> 1468 | 12 -> 5 | 0 | flies |
| FLASH Skilled | Pure | 1 | +1.77 | 234 -> 80 | 0 -> 0 | 0 | flies |
| FLASH Elite | 2048 | 1 | +0.09 | 6 -> 21 | 0 -> 0 | 0 | absorbs |
| FLASH Elite | HD | 4 | +1.35 | 235 -> 149 | 0 -> 0 | 0 | flies |
| FLASH Elite | Omega | 1 | +0.29 | 41 -> 33 | 0 -> 0 | 0 | flies |
| FLASH Elite | Pulse | 12 | +4.66 | 1351 -> 1096 | 1 -> 0 | 0 | flies |
| FLASH Elite | Pure | 1 | +1.14 | 174 -> 129 | 0 -> 0 | 0 | flies |
| FLASH Ace | 2048 | 1 | +0.09 | 10 -> 12 | 0 -> 0 | 0 | absorbs |
| FLASH Ace | HD | 4 | +0.89 | 428 -> 202 | 0 -> 0 | 0 | flies |
| FLASH Ace | Omega | 1 | +0.23 | 61 -> 18 | 0 -> 0 | 0 | flies |
| FLASH Ace | Pulse | 12 | +2.93 | 1479 -> 1486 | 3 -> 1 | 0 | absorbs |
| FLASH Ace | Pure | 1 | +1.02 | 136 -> 64 | 0 -> 0 | 0 | flies |
| RAPIER Novice | 2048 | 1 | +0.82 | 159 -> 119 | 0 -> 0 | 0 | flies |
| RAPIER Novice | HD | 4 | +8.11 | 3278 -> 1378 | 0 -> 0 | 0 | flies |
| RAPIER Novice | Omega | 1 | +1.31 | 679 -> 551 | 0 -> 0 | 0 | flies |
| RAPIER Novice | Pulse | 12 | +26.83 | 13740 -> 5400 | 1 -> 1 | 1 | absorbs |
| RAPIER Novice | Pure | 1 | +2.54 | 110 -> 150 | 0 -> 0 | 0 | absorbs |
| RAPIER Skilled | 2048 | 1 | +0.34 | 30 -> 73 | 0 -> 0 | 0 | absorbs |
| RAPIER Skilled | HD | 4 | +4.58 | 1007 -> 495 | 0 -> 0 | 0 | flies |
| RAPIER Skilled | Omega | 1 | +0.76 | 60 -> 67 | 0 -> 0 | 0 | absorbs |
| RAPIER Skilled | Pulse | 12 | +13.69 | 3237 -> 2716 | 2 -> 0 | 0 | flies |
| RAPIER Skilled | Pure | 1 | +1.70 | 116 -> 60 | 0 -> 0 | 0 | flies |
| RAPIER Elite | 2048 | 1 | +0.15 | 54 -> 57 | 0 -> 0 | 0 | absorbs |
| RAPIER Elite | HD | 4 | +4.44 | 735 -> 398 | 0 -> 0 | 0 | flies |
| RAPIER Elite | Omega | 1 | +0.45 | 58 -> 72 | 0 -> 0 | 0 | absorbs |
| RAPIER Elite | Pulse | 12 | +8.25 | 2246 -> 2273 | 3 -> 2 | 0 | absorbs |
| RAPIER Elite | Pure | 1 | +1.94 | 187 -> 166 | 0 -> 0 | 0 | flies |
| RAPIER Ace | 2048 | 1 | +0.14 | 58 -> 77 | 0 -> 1 | 1 | absorbs |
| RAPIER Ace | HD | 4 | +1.94 | 572 -> 794 | 0 -> 0 | 0 | absorbs |
| RAPIER Ace | Omega | 1 | +0.33 | 95 -> 167 | 0 -> 0 | 0 | absorbs |
| RAPIER Ace | Pulse | 12 | +5.89 | 2401 -> 3229 | 4 -> 2 | 0 | absorbs |
| RAPIER Ace | Pure | 1 | +1.20 | 195 -> 140 | 0 -> 0 | 0 | flies |
| PHANTOM Novice | 2048 | 1 | +1.55 | 146 -> 197 | 0 -> 0 | 0 | absorbs |
| PHANTOM Novice | HD | 4 | +10.71 | 3400 -> 1356 | 1 -> 1 | 1 | absorbs |
| PHANTOM Novice | Omega | 1 | +2.66 | 1281 -> 453 | 0 -> 0 | 0 | flies |
| PHANTOM Novice | Pulse | 12 | +36.37 | 12467 -> 7200 | 47 -> 8 | 2 | absorbs |
| PHANTOM Novice | Pure | 1 | +2.68 | 81 -> 178 | 0 -> 0 | 0 | absorbs |
| PHANTOM Skilled | 2048 | 1 | +1.14 | 53 -> 99 | 3 -> 0 | 0 | absorbs |
| PHANTOM Skilled | HD | 4 | +7.00 | 876 -> 543 | 0 -> 1 | 1 | absorbs |
| PHANTOM Skilled | Omega | 1 | +1.31 | 297 -> 287 | 0 -> 0 | 0 | flies |
| PHANTOM Skilled | Pulse | 12 | +20.89 | 3479 -> 3658 | 2 -> 3 | 1 | absorbs |
| PHANTOM Skilled | Pure | 1 | +2.42 | 103 -> 103 | 0 -> 0 | 0 | flies |
| PHANTOM Elite | 2048 | 1 | +0.86 | 58 -> 165 | 1 -> 0 | 0 | absorbs |
| PHANTOM Elite | HD | 4 | +5.02 | 443 -> 499 | 1 -> 2 | 0 | absorbs |
| PHANTOM Elite | Omega | 1 | +1.14 | 175 -> 145 | 0 -> 0 | 0 | flies |
| PHANTOM Elite | Pulse | 12 | +12.99 | 2264 -> 3693 | 4 -> 3 | 0 | absorbs |
| PHANTOM Elite | Pure | 1 | +1.26 | 132 -> 125 | 0 -> 0 | 0 | flies |
| PHANTOM Ace | 2048 | 1 | +0.34 | 64 -> 150 | 0 -> 0 | 0 | absorbs |
| PHANTOM Ace | HD | 4 | +2.80 | 613 -> 1029 | 0 -> 4 | 2 | absorbs |
| PHANTOM Ace | Omega | 1 | +0.45 | 101 -> 188 | 0 -> 0 | 0 | absorbs |
| PHANTOM Ace | Pulse | 12 | +8.84 | 2580 -> 4994 | 8 -> 2 | 0 | absorbs |
| PHANTOM Ace | Pure | 1 | +1.45 | 172 -> 180 | 0 -> 0 | 0 | absorbs |
| SUPERPHANTOM Novice | 2048 | 1 | +5.30 | 5722 -> 3974 | 0 -> 0 | 0 | flies |
| SUPERPHANTOM Skilled | 2048 | 1 | +0.00 | 5120 -> 4937 | 12 -> 3 | 0 | absorbs |
| SUPERPHANTOM Elite | 2048 | 1 | +0.00 | 6377 -> 5826 | 22 -> 7 | 0 | absorbs |
| SUPERPHANTOM Ace | 2048 | 1 | +1.82 | 5550 -> 5216 | 42 -> 12 | 0 | flies |

**Whole races at the cells that changed** (RAPIER Skilled and Elite; switch
off and on, same seed, 4 seeds a circuit; `races_pulse`, `races_others`). The
median lap change is at most 0.2 s in every row. Shield is the field's mean at
the end of each of the first three laps, and at the end of the run, each
labelled. Of the on-branch wrecks, two fall inside a stint, both slot 7 on
Pulse `16_Track` (Elite seed 3 tick 7,794; Skilled seed 2 tick 9,014), and
both are the shield cost, not the driving: traced tick by tick
(`OAG_SWEEP_WRECK_TRACE=1 OAG_SWEEP_TRACK=16_`, `races_pulse`), the craft
starts the stint on 9.1 and 15.8 shield, takes no wall contact in it (wall
ticks flat at 41 and 293), and is drained to zero by weapon damage in its last
second (12 and 40 ticks), where the forgone absorb (about 18) would have
covered either hit. The rest come from crafts that flew no stint or long
after one (934 to 4,777 ticks), the divergence of a changed race. Pulse Elite
wrecks 6 -> 15 is that divergence plus the one in-stint wreck.

| Title, level | Races | Stints a race | Lap on - off, median | Walls off -> on | Rescues off -> on | Field shield at each lap end, off | Field shield at each lap end, on | End shield, off -> on | Wrecks off -> on |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2048 Elite | 4 | 8.8 | -0.20 s | 327 -> 314 | 4 -> 1 | 94.2, 93.8, 89.2 | 88.5, 80.1, 82.5 | 82.2 -> 77.0 | 1 -> 0 |
| 2048 Skilled | 4 | 8.5 | -0.20 s | 573 -> 568 | 0 -> 0 | 101.1, 102.0, 100.6 | 103.0, 100.8, 97.2 | 91.0 -> 99.3 | 1 -> 0 |
| HD Elite | 16 | 4.6 | -0.10 s | 3748 -> 3521 | 0 -> 1 | 91.0, 89.2, 83.8 | 90.6, 86.6, 84.9 | 81.2 -> 80.4 | 1 -> 3 |
| HD Skilled | 16 | 4.5 | -0.20 s | 7704 -> 7653 | 2 -> 2 | 90.4, 82.0, 77.2 | 90.3, 84.5, 78.2 | 74.1 -> 73.4 | 1 -> 0 |
| Omega Elite | 4 | 3.2 | +0.00 s | 288 -> 369 | 1 -> 0 | 90.4, 90.1, 86.2 | 91.5, 82.3, 81.2 | 81.8 -> 77.8 | 0 -> 0 |
| Omega Skilled | 4 | 3.2 | -0.10 s | 664 -> 546 | 0 -> 0 | 94.1, 87.6, 87.0 | 93.6, 88.0, 86.6 | 84.2 -> 83.2 | 0 -> 0 |
| Pulse Elite | 48 | 0.8 | +0.00 s | 13897 -> 14329 | 29 -> 29 | 87.3, 80.8, 77.1 | 87.3, 79.9, 76.9 | 73.1 -> 70.7 | 6 -> 15 |
| Pulse Skilled | 48 | 0.9 | +0.00 s | 26248 -> 27397 | 6 -> 9 | 86.8, 80.7, 77.6 | 86.0, 80.0, 76.6 | 73.1 -> 71.5 | 8 -> 7 |
| Pure Elite | 4 | 1.5 | +0.10 s | 1499 -> 1297 | 1 -> 1 | 76.8, 74.6, 66.4 | 75.7, 73.4, 67.2 | 50.9 -> 55.6 | 3 -> 4 |
| Pure Skilled | 4 | 2.5 | -0.10 s | 1078 -> 1016 | 0 -> 0 | 77.1, 66.4, 59.1 | 80.0, 72.8, 59.0 | 51.9 -> 50.0 | 4 -> 5 |

### An opponent's Autopilot, wired below PHANTOM (2026-10-20)

**Superseded on 2026-10-20 by the class and difficulty rule** (previous
section): this is the class-only rule and the measurement it rested on, kept
for its method and evidence. Its numbers predate the Zone route re-commit.


**An opponent on this project's driver that holds an Autopilot flies the
original's player driver for the pickup's `time` at VENOM and FLASH (and
Pure's VECTOR), and absorbs it at RAPIER and PHANTOM.** Chosen, not measured,
no confidence score: the original's own field never fires one outside an
Eliminator (below), so this is a rule of ours (2026-10-19: fire it if
autopilot helps them or speeds them up, wired below PHANTOM), applied per
class from the measurement of this engine below. RAPIER is held off by that
measurement, not by the rule. The rule is title data,
`oag_title::opponent_autopilot::BELOW_RAPIER` on all five titles
(`RaceDefaults::opponent_autopilot`, every switch `Origin::Chosen`), read at
load at the race's class; `RaceSim::set_opponent_autopilot` overrides it for
the sweep. The original-AI field (the campaign) keeps the absorb.

**Today an opponent draws it.** The `ai` column gives the Autopilot 5.8 % of
a draw on every Pulse class, 6.3 to 6.8 % on Pure's four lower classes and
11.6 % on its Phantom, and 14 % on HD, Omega and 2048. The weapon chain in
`Race::spend_opponent_pickup` engages it or absorbs it on the tick it lands.

**Method: paired forks, judged over a distribution.** `opponent_autopilot_sweep`
(`crates/raceplay`) snapshots a weapons-on single race (player on
`--autopilot`) every 600 ticks from tick 900, eight forks a seed on seeds 1
to 8, cycling the opponent slot. Branch A absorbs (the absorb's energy is not
paid, so A's shield is given with and without it). Branch B arms the authored
`time` (5 s on every title here) and flies `oag_ai::original::Autopilot`.
Both run the stint plus 3 s. Each cell runs at the five
`perturb::GATE` scales of airborne gravity (`crates/raceplay/tests/perturb`),
so a cell is five runs of 64 forks, and the tables give the median run.
Reproduce:

```sh
OAG_SWEEP=1 OAG_SWEEP_GATE=1 OAG_SWEEP_SEEDS=8 OAG_REQUIRE_GAME_DATA=1 \
    OAG_SWEEP_CLASS=FLASH OAG_SWEEP_DIFFICULTY=ace OAG_SWEEP_TRACK=05_ \
    cargo nextest run -p oag-raceplay --run-ignored all opponent_autopilot_sweep::pulse --no-capture
# the hd, pure, omega and vita_2048 tests run the other titles;
# OAG_SWEEP_NO_WEAPONS=1 and OAG_SWEEP_TRACE=<seed>,<trigger tick> narrow it.
```

**The rule that decides a class** (chosen, not measured). A class flies the
pickup when, over its cells: the median gain is positive on all but at most
one cell, and that one loses under 0.1 s (FLASH: Pulse `14_Track` Ace,
-0.04 s, all five runs at or under zero); the walls summed over cell medians
do not rise; rescues summed over every run do not rise; and no cell whose
absorb branch had no rescue in any run gets more than one (the threshold of
one is chosen). VENOM passes and PHANTOM fails it, which is what the earlier
VENOM and PHANTOM runs established; FLASH passes; RAPIER fails.

| Class, level | Cells | Median gain > 0 | Median walls up | Walls A -> B (sum of medians) | Rescues A -> B (all runs) | Stints | Shield change a stint: A / A with the absorb / B |
| --- | --- | --- | --- | --- | --- | --- | --- |
| VECTOR Novice | 1 | 1 | 0 | 17 -> 0 | 0 -> 0 | 320 | -1.0 / +11.0 / -1.0 |
| VECTOR Ace | 1 | 1 | 0 | 103 -> 38 | 1 -> 0 | 320 | -2.1 / +9.9 / -2.4 |
| VENOM Novice | 19 | 19 | 1 | 10869 -> 4074 | 9 -> 2 | 6080 | -1.7 / +17.9 / -1.1 |
| VENOM Ace | 19 | 19 | 2 | 1552 -> 721 | 22 -> 12 | 6080 | -1.9 / +17.7 / -1.8 |
| FLASH Novice | 19 | 19 | 1 | 14200 -> 4374 | 40 -> 17 | 6080 | -2.0 / +17.6 / -1.1 |
| FLASH Ace | 19 | 18 | 6 | 2114 -> 1416 | 21 -> 6 | 6080 | -1.8 / +17.8 / -1.9 |
| RAPIER Novice | 19 | 19 | 1 | 17966 -> 7556 | 23 -> 7 | 6080 | -2.4 / +17.2 / -1.5 |
| RAPIER Ace | 19 | 19 | 10 | 3321 -> 4406 | 26 -> 20 | 6080 | -1.6 / +18.0 / -1.9 |
| PHANTOM Ace | 16 | 16 | 12 | 3193 -> 5337 | 40 -> 28 | 5120 | -1.4 / +18.6 / -2.1 |

- **FLASH: on.** Faster on 37 of 38 cells (Pulse `14_Track` Ace loses
  0.04 s); walls fall in total at both levels; rescues 40 -> 17 (Novice) and
  21 -> 6 (Ace). What it pays: walls rise on 6 Ace cells, five of them Pulse
  beyond the absorb's own maximum over the five runs (03 29 -> 55, 05 56 -> 103,
  06 233 -> 291, 07 95 -> 161, 09 62 -> 116), and one rescue on HD Ubermall
  Novice where the absorb had none.
- **RAPIER: off, by the data.** Faster on every cell, but at Ace walls rise on
  10 of 19 cells and 3,321 -> 4,406 in total, five beyond the absorb's maximum
  (HD `12_sol_2` 217 -> 513, Omega 95 -> 167, Pulse 02 175 -> 471, 05
  106 -> 268, 07 214 -> 739), and rescues appear where the absorb had none on
  2048 (0 -> 4) and HD amphiseum (0 -> 1); at Novice Pulse 03 goes 0 -> 4.
  That is PHANTOM's cost pattern. **RAPIER Novice alone was clean** in total
  (walls 17,966 -> 7,556, rescues 23 -> 7), and is lost with it because the
  switch has no difficulty axis.
- **PHANTOM: off.** Walls rise on 12 of 16 cells (3,193 -> 5,337); HD rescues
  0 -> 18 over 1,280 stints (12_sol_2 15, amphiseum 3), most in the 3 s after
  the handback (`ResetZone`, 60 to 170 ticks after it in the first run): the
  craft is handed back to our driver faster than its plan carries. Pulse's
  rescues fall 40 -> 10.
- **Shield is a cost by construction.** B forgoes the absorb, about 18 a
  stint (10 on Pure), an upper bound because the pool caps.

Per title (sums over the cells of the table below; walls are sums of cell
medians, rescues sums over every run):

| Class, level | Title | Cells | Faster (median) | Walls up | Walls A -> B | Rescues A -> B |
| --- | --- | --- | --- | --- | --- | --- |
| VECTOR Novice | Pure | 1 | 1 | 0 | 17 -> 0 | 0 -> 0 |
| VECTOR Ace | Pure | 1 | 1 | 0 | 103 -> 38 | 1 -> 0 |
| VENOM Novice | 2048 | 1 | 1 | 0 | 21 -> 9 | 0 -> 0 |
| VENOM Novice | HD | 4 | 4 | 0 | 1467 -> 803 | 1 -> 0 |
| VENOM Novice | Omega | 1 | 1 | 0 | 437 -> 281 | 0 -> 0 |
| VENOM Novice | Pulse | 12 | 12 | 0 | 8881 -> 2903 | 8 -> 2 |
| VENOM Novice | Pure | 1 | 1 | 1 | 63 -> 78 | 0 -> 0 |
| VENOM Ace | 2048 | 1 | 1 | 0 | 3 -> 2 | 0 -> 0 |
| VENOM Ace | HD | 4 | 4 | 1 | 337 -> 141 | 2 -> 0 |
| VENOM Ace | Omega | 1 | 1 | 0 | 49 -> 19 | 1 -> 1 |
| VENOM Ace | Pulse | 12 | 12 | 1 | 1038 -> 462 | 18 -> 10 |
| VENOM Ace | Pure | 1 | 1 | 0 | 125 -> 97 | 1 -> 1 |
| FLASH Novice | 2048 | 1 | 1 | 0 | 62 -> 18 | 0 -> 0 |
| FLASH Novice | HD | 4 | 4 | 0 | 1784 -> 672 | 1 -> 1 |
| FLASH Novice | Omega | 1 | 1 | 0 | 431 -> 129 | 0 -> 0 |
| FLASH Novice | Pulse | 12 | 12 | 1 | 11838 -> 3475 | 39 -> 16 |
| FLASH Novice | Pure | 1 | 1 | 0 | 85 -> 80 | 0 -> 0 |
| FLASH Ace | 2048 | 1 | 1 | 1 | 10 -> 12 | 0 -> 0 |
| FLASH Ace | HD | 4 | 4 | 0 | 428 -> 202 | 2 -> 1 |
| FLASH Ace | Omega | 1 | 1 | 0 | 61 -> 18 | 0 -> 0 |
| FLASH Ace | Pulse | 12 | 11 | 5 | 1479 -> 1120 | 18 -> 5 |
| FLASH Ace | Pure | 1 | 1 | 0 | 136 -> 64 | 1 -> 0 |
| RAPIER Novice | 2048 | 1 | 1 | 0 | 159 -> 119 | 0 -> 0 |
| RAPIER Novice | HD | 4 | 4 | 0 | 3278 -> 1378 | 5 -> 1 |
| RAPIER Novice | Omega | 1 | 1 | 0 | 679 -> 551 | 0 -> 0 |
| RAPIER Novice | Pulse | 12 | 12 | 0 | 13740 -> 5358 | 18 -> 6 |
| RAPIER Novice | Pure | 1 | 1 | 1 | 110 -> 150 | 0 -> 0 |
| RAPIER Ace | 2048 | 1 | 1 | 1 | 58 -> 77 | 0 -> 4 |
| RAPIER Ace | HD | 4 | 4 | 1 | 572 -> 794 | 1 -> 1 |
| RAPIER Ace | Omega | 1 | 1 | 1 | 95 -> 167 | 0 -> 0 |
| RAPIER Ace | Pulse | 12 | 12 | 7 | 2401 -> 3228 | 24 -> 15 |
| RAPIER Ace | Pure | 1 | 1 | 0 | 195 -> 140 | 1 -> 0 |
| PHANTOM Ace | HD | 4 | 4 | 3 | 613 -> 1029 | 0 -> 18 |
| PHANTOM Ace | Pulse | 12 | 12 | 9 | 2580 -> 4308 | 40 -> 10 |

Every cell (64 forks a run, five runs; walls are wall-contact ticks; HD's
default circuit is Talon's Junction):

| Class, level | Cell | runs | Median gain, s (min to max) | Wall ticks A -> B, median (max) | Rescues A -> B, median (max) | Rescues A -> B, sum over runs |
| --- | --- | --- | --- | --- | --- | --- |
| VECTOR Novice | Pure default | 5 | +1.56 (+1.19 to +1.69) | 17 -> 0 (45 -> 8) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VECTOR Ace | Pure default | 5 | +0.44 (+0.37 to +0.47) | 103 -> 38 (147 -> 79) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| VENOM Novice | 2048 default | 5 | +0.66 (+0.65 to +0.67) | 21 -> 9 (26 -> 10) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | HD 05_ubermall | 5 | +0.78 (+0.72 to +0.80) | 123 -> 5 (237 -> 32) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | HD 12_sol_2 | 5 | +1.17 (+1.12 to +1.37) | 880 -> 519 (974 -> 543) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| VENOM Novice | HD amphiseum | 5 | +0.63 (+0.60 to +0.68) | 154 -> 73 (202 -> 76) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | HD talons_junction | 5 | +0.87 (+0.78 to +0.89) | 310 -> 206 (333 -> 221) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Omega default | 5 | +0.70 (+0.65 to +0.83) | 437 -> 281 (532 -> 297) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pulse 01 | 5 | +0.94 (+0.88 to +0.98) | 468 -> 23 (522 -> 33) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pulse 02 | 5 | +1.06 (+0.95 to +1.13) | 1419 -> 90 (1534 -> 130) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pulse 03 | 5 | +0.53 (+0.49 to +0.54) | 841 -> 403 (1004 -> 608) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pulse 04 | 5 | +0.82 (+0.81 to +0.91) | 726 -> 548 (840 -> 608) | 0 -> 0 (2 -> 0) | 2 -> 0 |
| VENOM Novice | Pulse 05 | 5 | +0.60 (+0.56 to +0.61) | 422 -> 4 (455 -> 80) | 0 -> 0 (1 -> 1) | 2 -> 1 |
| VENOM Novice | Pulse 06 | 5 | +1.85 (+0.91 to +2.05) | 1061 -> 289 (1244 -> 358) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| VENOM Novice | Pulse 07 | 5 | +3.73 (+3.48 to +4.29) | 1848 -> 627 (2252 -> 866) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| VENOM Novice | Pulse 09 | 5 | +0.43 (+0.38 to +0.51) | 365 -> 228 (433 -> 233) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pulse 10 | 5 | +0.58 (+0.56 to +0.63) | 618 -> 175 (627 -> 192) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| VENOM Novice | Pulse 13 | 5 | +0.86 (+0.71 to +0.96) | 115 -> 61 (201 -> 94) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| VENOM Novice | Pulse 14 | 5 | +0.60 (+0.55 to +0.75) | 455 -> 103 (673 -> 183) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pulse 16 | 5 | +0.40 (+0.37 to +0.45) | 543 -> 352 (628 -> 442) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Novice | Pure default | 5 | +1.97 (+1.89 to +2.08) | 63 -> 78 (91 -> 86) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | 2048 default | 5 | +0.08 (+0.07 to +0.12) | 3 -> 2 (10 -> 4) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | HD 05_ubermall | 5 | +0.04 (+0.02 to +0.10) | 47 -> 11 (77 -> 21) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | HD 12_sol_2 | 5 | +0.54 (+0.47 to +0.58) | 81 -> 98 (129 -> 115) | 0 -> 0 (1 -> 0) | 2 -> 0 |
| VENOM Ace | HD amphiseum | 5 | +0.22 (+0.14 to +0.27) | 92 -> 6 (140 -> 22) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | HD talons_junction | 5 | +0.11 (+0.06 to +0.14) | 117 -> 26 (134 -> 43) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Omega default | 5 | +0.27 (+0.25 to +0.28) | 49 -> 19 (102 -> 41) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| VENOM Ace | Pulse 01 | 5 | +0.06 (+0.01 to +0.15) | 66 -> 23 (162 -> 45) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 02 | 5 | +0.06 (+0.03 to +0.08) | 55 -> 46 (126 -> 85) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 03 | 5 | +0.19 (+0.09 to +0.21) | 41 -> 0 (49 -> 36) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 04 | 5 | +0.18 (+0.01 to +0.31) | 130 -> 4 (160 -> 46) | 0 -> 0 (2 -> 0) | 2 -> 0 |
| VENOM Ace | Pulse 05 | 5 | +0.03 (+0.02 to +0.05) | 119 -> 63 (156 -> 101) | 3 -> 2 (4 -> 3) | 15 -> 10 |
| VENOM Ace | Pulse 06 | 5 | +0.18 (+0.13 to +0.23) | 58 -> 98 (100 -> 157) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 07 | 5 | +1.32 (+1.08 to +1.53) | 140 -> 77 (194 -> 284) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 09 | 5 | +0.05 (+0.01 to +0.09) | 85 -> 17 (124 -> 25) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 10 | 5 | +0.28 (+0.22 to +0.46) | 97 -> 46 (190 -> 74) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| VENOM Ace | Pulse 13 | 5 | +0.37 (+0.29 to +0.40) | 69 -> 45 (75 -> 53) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 14 | 5 | +0.01 (+0.00 to +0.02) | 72 -> 21 (100 -> 31) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pulse 16 | 5 | +0.02 (+0.00 to +0.04) | 106 -> 22 (116 -> 39) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| VENOM Ace | Pure default | 5 | +0.91 (+0.73 to +1.11) | 125 -> 97 (160 -> 110) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| FLASH Novice | 2048 default | 5 | +0.68 (+0.66 to +0.73) | 62 -> 18 (228 -> 34) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | HD 05_ubermall | 5 | +0.71 (+0.63 to +0.76) | 121 -> 65 (160 -> 98) | 0 -> 0 (0 -> 1) | 0 -> 1 |
| FLASH Novice | HD 12_sol_2 | 5 | +2.38 (+2.27 to +2.45) | 779 -> 264 (827 -> 302) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| FLASH Novice | HD amphiseum | 5 | +1.43 (+1.34 to +1.76) | 286 -> 106 (306 -> 141) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | HD talons_junction | 5 | +1.01 (+0.91 to +1.07) | 598 -> 237 (651 -> 272) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Omega default | 5 | +1.13 (+1.09 to +1.15) | 431 -> 129 (559 -> 149) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 01 | 5 | +0.79 (+0.76 to +0.85) | 285 -> 92 (294 -> 148) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 02 | 5 | +1.02 (+0.97 to +1.37) | 1492 -> 662 (1637 -> 740) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 03 | 5 | +1.50 (+1.36 to +1.58) | 1028 -> 306 (1074 -> 326) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 04 | 5 | +1.49 (+1.43 to +1.87) | 478 -> 42 (580 -> 120) | 0 -> 0 (2 -> 0) | 2 -> 0 |
| FLASH Novice | Pulse 05 | 5 | +0.47 (+0.45 to +0.54) | 65 -> 106 (257 -> 113) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 06 | 5 | +2.36 (+2.06 to +2.39) | 1916 -> 547 (2114 -> 833) | 7 -> 3 (10 -> 4) | 35 -> 16 |
| FLASH Novice | Pulse 07 | 5 | +5.14 (+4.78 to +5.75) | 1999 -> 756 (2689 -> 962) | 0 -> 0 (1 -> 0) | 2 -> 0 |
| FLASH Novice | Pulse 09 | 5 | +1.71 (+1.61 to +1.79) | 1244 -> 55 (1541 -> 72) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 10 | 5 | +1.94 (+1.76 to +2.07) | 899 -> 46 (1004 -> 65) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 13 | 5 | +1.80 (+1.27 to +1.87) | 455 -> 123 (481 -> 182) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 14 | 5 | +0.83 (+0.78 to +0.87) | 990 -> 203 (1006 -> 327) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pulse 16 | 5 | +0.95 (+0.91 to +1.21) | 987 -> 537 (1254 -> 641) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Novice | Pure default | 5 | +2.41 (+2.10 to +2.50) | 85 -> 80 (129 -> 92) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | 2048 default | 5 | +0.09 (+0.08 to +0.12) | 10 -> 12 (40 -> 16) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | HD 05_ubermall | 5 | +0.11 (+0.05 to +0.16) | 60 -> 15 (107 -> 40) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | HD 12_sol_2 | 5 | +0.48 (+0.42 to +0.61) | 200 -> 121 (250 -> 174) | 0 -> 0 (1 -> 1) | 2 -> 1 |
| FLASH Ace | HD amphiseum | 5 | +0.13 (+0.11 to +0.18) | 81 -> 20 (137 -> 41) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | HD talons_junction | 5 | +0.17 (+0.14 to +0.24) | 87 -> 46 (125 -> 71) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Omega default | 5 | +0.23 (+0.14 to +0.37) | 61 -> 18 (84 -> 62) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 01 | 5 | +0.07 (+0.04 to +0.09) | 146 -> 32 (202 -> 41) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 02 | 5 | +0.04 (+0.03 to +0.06) | 149 -> 140 (202 -> 170) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 03 | 5 | +0.16 (+0.15 to +0.19) | 29 -> 55 (53 -> 60) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 04 | 5 | +0.17 (+0.12 to +0.22) | 75 -> 31 (120 -> 67) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| FLASH Ace | Pulse 05 | 5 | +0.03 (+0.02 to +0.04) | 56 -> 103 (78 -> 142) | 3 -> 1 (5 -> 3) | 16 -> 5 |
| FLASH Ace | Pulse 06 | 5 | +0.28 (+0.23 to +0.29) | 233 -> 291 (259 -> 313) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 07 | 5 | +1.17 (+0.98 to +1.34) | 95 -> 161 (140 -> 299) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| FLASH Ace | Pulse 09 | 5 | +0.04 (+0.02 to +0.07) | 62 -> 116 (82 -> 138) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 10 | 5 | +0.23 (+0.20 to +0.24) | 165 -> 30 (232 -> 56) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 13 | 5 | +0.60 (+0.52 to +0.67) | 218 -> 23 (254 -> 88) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 14 | 5 | -0.04 (-0.04 to +0.00) | 66 -> 52 (115 -> 82) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pulse 16 | 5 | +0.21 (+0.13 to +0.30) | 185 -> 86 (236 -> 95) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| FLASH Ace | Pure default | 5 | +1.02 (+0.72 to +1.06) | 136 -> 64 (189 -> 393) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| RAPIER Novice | 2048 default | 5 | +0.82 (+0.77 to +0.88) | 159 -> 119 (232 -> 185) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | HD 05_ubermall | 5 | +1.78 (+1.70 to +2.16) | 410 -> 172 (476 -> 282) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| RAPIER Novice | HD 12_sol_2 | 5 | +2.71 (+2.52 to +2.83) | 834 -> 669 (976 -> 756) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| RAPIER Novice | HD amphiseum | 5 | +1.17 (+1.17 to +1.38) | 694 -> 223 (745 -> 259) | 0 -> 0 (2 -> 0) | 3 -> 0 |
| RAPIER Novice | HD talons_junction | 5 | +2.45 (+2.38 to +2.65) | 1340 -> 314 (1362 -> 315) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Omega default | 5 | +1.31 (+1.12 to +1.45) | 679 -> 551 (724 -> 629) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pulse 01 | 5 | +1.91 (+1.79 to +2.12) | 369 -> 104 (513 -> 133) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pulse 02 | 5 | +1.26 (+1.02 to +1.42) | 1059 -> 663 (1148 -> 811) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pulse 03 | 5 | +2.37 (+2.26 to +2.52) | 855 -> 212 (935 -> 284) | 0 -> 1 (0 -> 2) | 0 -> 4 |
| RAPIER Novice | Pulse 04 | 5 | +1.34 (+1.34 to +1.64) | 817 -> 576 (971 -> 712) | 0 -> 0 (1 -> 0) | 2 -> 0 |
| RAPIER Novice | Pulse 05 | 5 | +0.65 (+0.62 to +0.71) | 308 -> 134 (333 -> 216) | 0 -> 0 (1 -> 0) | 2 -> 0 |
| RAPIER Novice | Pulse 06 | 5 | +2.48 (+1.86 to +3.30) | 1009 -> 778 (1351 -> 858) | 0 -> 0 (2 -> 0) | 2 -> 0 |
| RAPIER Novice | Pulse 07 | 5 | +6.16 (+5.76 to +7.35) | 2936 -> 954 (3311 -> 1056) | 1 -> 0 (7 -> 1) | 11 -> 1 |
| RAPIER Novice | Pulse 09 | 5 | +0.75 (+0.71 to +0.79) | 1145 -> 649 (1263 -> 810) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pulse 10 | 5 | +2.61 (+2.43 to +3.01) | 725 -> 167 (848 -> 231) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| RAPIER Novice | Pulse 13 | 5 | +3.09 (+2.90 to +3.32) | 460 -> 383 (618 -> 525) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pulse 14 | 5 | +1.80 (+1.66 to +2.04) | 2011 -> 344 (2130 -> 419) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pulse 16 | 5 | +2.41 (+2.33 to +2.85) | 2046 -> 394 (2142 -> 469) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Novice | Pure default | 5 | +2.54 (+2.52 to +2.77) | 110 -> 150 (135 -> 209) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | 2048 default | 5 | +0.14 (+0.13 to +0.20) | 58 -> 77 (95 -> 82) | 0 -> 1 (0 -> 1) | 0 -> 4 |
| RAPIER Ace | HD 05_ubermall | 5 | +0.28 (+0.27 to +0.33) | 84 -> 16 (112 -> 33) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| RAPIER Ace | HD 12_sol_2 | 5 | +0.85 (+0.76 to +0.97) | 217 -> 513 (301 -> 555) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | HD amphiseum | 5 | +0.28 (+0.21 to +0.34) | 147 -> 146 (257 -> 170) | 0 -> 0 (0 -> 1) | 0 -> 1 |
| RAPIER Ace | HD talons_junction | 5 | +0.53 (+0.52 to +0.62) | 124 -> 119 (189 -> 129) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Omega default | 5 | +0.33 (+0.25 to +0.44) | 95 -> 167 (141 -> 235) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 01 | 5 | +0.19 (+0.17 to +0.30) | 144 -> 71 (211 -> 92) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 02 | 5 | +0.04 (+0.00 to +0.09) | 175 -> 471 (232 -> 593) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 03 | 5 | +0.39 (+0.37 to +0.44) | 92 -> 99 (128 -> 275) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 04 | 5 | +0.38 (+0.23 to +0.39) | 137 -> 258 (260 -> 293) | 0 -> 0 (1 -> 0) | 2 -> 0 |
| RAPIER Ace | Pulse 05 | 5 | +0.04 (+0.02 to +0.06) | 106 -> 268 (165 -> 323) | 4 -> 2 (7 -> 5) | 19 -> 14 |
| RAPIER Ace | Pulse 06 | 5 | +0.83 (+0.70 to +0.91) | 445 -> 515 (609 -> 681) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 07 | 5 | +1.82 (+1.53 to +2.19) | 214 -> 739 (284 -> 904) | 0 -> 0 (1 -> 0) | 2 -> 0 |
| RAPIER Ace | Pulse 09 | 5 | +0.19 (+0.16 to +0.20) | 149 -> 175 (176 -> 201) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 10 | 5 | +0.53 (+0.44 to +0.63) | 196 -> 130 (244 -> 166) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 13 | 5 | +1.00 (+0.96 to +1.11) | 230 -> 151 (372 -> 223) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| RAPIER Ace | Pulse 14 | 5 | +0.11 (+0.06 to +0.12) | 237 -> 178 (275 -> 210) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pulse 16 | 5 | +0.37 (+0.34 to +0.43) | 276 -> 173 (290 -> 195) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| RAPIER Ace | Pure default | 5 | +1.20 (+1.00 to +1.77) | 195 -> 140 (556 -> 210) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| PHANTOM Ace | HD 05_ubermall | 5 | +0.85 (+0.76 to +0.91) | 80 -> 116 (127 -> 150) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | HD 12_sol_2 | 5 | +0.95 (+0.90 to +1.00) | 160 -> 422 (178 -> 453) | 0 -> 3 (0 -> 4) | 0 -> 15 |
| PHANTOM Ace | HD amphiseum | 5 | +0.35 (+0.32 to +0.41) | 183 -> 317 (298 -> 371) | 0 -> 1 (0 -> 1) | 0 -> 3 |
| PHANTOM Ace | HD talons_junction | 5 | +0.65 (+0.57 to +0.71) | 190 -> 174 (205 -> 206) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 01 | 5 | +0.55 (+0.43 to +0.59) | 125 -> 226 (165 -> 309) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 02 | 5 | +0.18 (+0.14 to +0.46) | 182 -> 548 (222 -> 628) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 03 | 5 | +0.81 (+0.73 to +0.92) | 144 -> 192 (192 -> 272) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 04 | 5 | +0.46 (+0.34 to +0.51) | 172 -> 290 (243 -> 378) | 2 -> 0 (3 -> 0) | 10 -> 0 |
| PHANTOM Ace | Pulse 05 | 5 | +0.14 (+0.08 to +0.26) | 131 -> 266 (152 -> 306) | 6 -> 2 (9 -> 4) | 28 -> 9 |
| PHANTOM Ace | Pulse 06 | 5 | +0.48 (+0.34 to +0.58) | 293 -> 721 (346 -> 796) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 07 | 5 | +3.09 (+2.75 to +3.45) | 375 -> 814 (501 -> 984) | 0 -> 0 (1 -> 0) | 1 -> 0 |
| PHANTOM Ace | Pulse 09 | 5 | +0.22 (+0.14 to +0.25) | 276 -> 275 (341 -> 386) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 10 | 5 | +1.13 (+1.00 to +1.36) | 207 -> 206 (267 -> 386) | 0 -> 0 (1 -> 1) | 1 -> 1 |
| PHANTOM Ace | Pulse 13 | 5 | +1.08 (+1.04 to +1.22) | 166 -> 252 (205 -> 418) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 14 | 5 | +0.52 (+0.41 to +0.56) | 304 -> 149 (355 -> 229) | 0 -> 0 (0 -> 0) | 0 -> 0 |
| PHANTOM Ace | Pulse 16 | 5 | +0.54 (+0.46 to +0.64) | 205 -> 369 (253 -> 427) | 0 -> 0 (0 -> 0) | 0 -> 0 |

**One handback gate was tried and dropped** (2026-10-19): end the stint for
good once `Driver::affords_boost` refuses the craft's current speed over the
next 120 ticks. It took every cell's median gain to zero (PHANTOM and VENOM,
all Pulse circuits and HD's four) because the plan almost never carries the
original's speed two seconds out.

**Two fixes the first run needed**, both in the opponent's path and both
pinned by `autopilot_original_ground_truth`:

1. **Keep the driver's place.** A cold stint searched the whole racing line
   for the craft, as the player's pickup does. On Pulse `05_Track` at
   `[-860, 41, -445]` that chose index 367 over the 2312 the opponent's
   driver held, and the original flew the craft into the wall (contact 42
   ticks in, rescued `Beneath` at 89). An opponent's driver is already
   located, so its stint does not search. Re-probed 2026-10-20 on the same
   fork (seed 2, tick 3,000, slot 4, now at `[-908, 44, -417]`): the driver
   is on route 1 at route index 2,349, and the ring's nearest point is index
   403 at y 99.
2. **Leave a jump's run-up to our driver** (`Driver::on_run_up`, the plan's
   own 450-unit reach). The original's player driver took `05_Track`'s jump
   at 125 where ours reaches 133 on the ramp, peaked at y 56 against 73, and
   landed on the deck below. Chosen, not measured. Weapons off, Pulse
   `05_Track`, 64 forks, rescues in the stint branch: no fix, Novice 4 and
   Ace 5; the first fix alone, 5 and 2; both, 1 and 0 (the absorb branch 1
   and 0).

**The player's own cold locate finds the route it is on (2026-10-20).** The
first fix left the player's pickup (and every other cold locate of a
person's craft: the finish-line handover, `--autopilot`, the network
`autopilot_wants`) on `RaceSim::locate_player_driver`'s whole-ring search. The
ring's own search is never wrong on the ring: every opponent of a Pulse VENOM
race, every 30 ticks on all twelve circuits, its warm driver against a cold
ring search (a one-off probe, not kept), 0 of 32,027 wrong. The defect is the branches: on route 1 of
`05_Track` (seed 2, tick 3,000, slot 4 at `[-908, 44, -417]`, route index
2,349) the ring's nearest point is index 403 at y 99, 55 units above the
craft, so a narrower ring search seeded near the craft's progress would still
pick the wrong deck. So the locate also searches every route's own samples
(`RaceSim::nearest_route_sample`) and takes a route's point when it is nearer,
setting the branching as past that route's split (`RouteLine::entered`, ours).
Slot 0 of an autopiloted Pulse VENOM race (seed 1, weapons on), cold-located
every 30 ticks and counted wrong when the located point is more than 10 units
further from the craft than its warm driver's: `05_Track` 42 of 215 -> 0,
`14_Track` 9 of 251 -> 0, the other ten circuits 0 -> 0
(`cold_locate_sweep`; `a_cold_locate_on_a_route_stays_on_the_route` pins 05).
**The after-count is near-automatic**: the fixed locate takes the nearest
point over a set that holds the warm driver's own, so "further than warm"
can hardly fire. The evidence is the point-against-point check: over the
same twelve races, the cold and warm points are more than 20 units apart on
five `05_Track` ticks (2,790, 2,820, 2,850, 4,860, 4,890), every one with the
craft grounded (`time_airborne` 0) at y 27 to 32 on route 1, the cold point
7 to 23 units from it and the warm driver's ring point 36 to 71 units away
on the deck above. No locate put a craft on the ring onto a route, in the
air or on the ground. Those five are a lead on the autopilot's own branch
tracking, not followed here.

**The original's driver re-commits onto an unplanned route (2026-10-20, lane
`zone-05-shield`).** `RaceSim::recommit` (the port of `Ai_ChooseBranch`'s state-2
re-commit) offered only routes with a verified speed plan, a filter that is
ours: it keeps this project's driver off a route it cannot pace. A lone craft
builds no route plans at all (`route_speed_plans` returns none below two
craft), so a Zone race on `05_Track` that fell short of the first jump onto
route 1's deck kept the Autopilot on the ring, aiming 20-70 units above the
craft: wall contact from tick 886, under 2 units/s by tick 2,000 and the
shield at 0 by tick 7,200, short of lap 2. In a Single Race the same fall
re-committed onto route 1, because the field's route plans existed. The
original's driver reads no plan, so the filter now applies only when this
project's driver flies (`steer_branching(slot, original)`); the original's
re-commits onto any route. The original does the same live: forced onto the
ring in Zone it falls to the lower deck and follows it with no contact
([zone-start.md](../ghidra/functions/psp-pulse-usa/zone-start.md#on-05_track-a-zone-craft-falls-short-of-the-first-jump-in-the-original-too-2026-10-20)).
Pinned by `zone_ground_truth::a_zone_craft_that_falls_short_of_05_tracks_first_jump_follows_the_deck_it_lands_on`.
Since 2026-12-25 the coin is no longer plan-gated for the original's driver
either, so a lone craft's Autopilot chooses route 1 at the fork half the time,
as the original's does ([who is offered which route](#who-is-offered-which-route-2026-12-25)).

**Whole races are inconclusive again.** Switch off and on, same seed, 4 seeds
a cell, Pulse 12 circuits, HD 4 and the default circuit of Pure, Omega and
2048, at Novice and Ace (`races_pulse`, `races_others`, `OAG_SWEEP_CLASS`):
the median lap change is at most 0.2 s in every row, and stints are too rare
to move a race at this sample. Shield is each opponent's at the end of each
lap (field mean) and at the end of the run, both labelled. A wreck is
reported with the ticks since that craft's last stint. FLASH: of the 29
on-branch wrecks logged (Pulse Ace 9, Novice 16, the other titles 4), five
came after a stint of that craft, the nearest 1,678 ticks after it ended,
so none falls inside a stint or its 180-tick tail; the rest are divergence.
Pulse rescues, both levels: 107 off, 103 on.

| Class | Title, level | Races | Stints a race | Lap change on - off, median | Walls off -> on | Rescues off -> on | Field shield at each lap end, off | Field shield at each lap end, on | End shield, off -> on | Wrecks, off -> on |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| FLASH | 2048 Ace | 4 | 6.0 | -0.10 s | 344 -> 270 | 0 -> 0 | 94.2, 88.3, 80.9 | 92.7, 84.2, 81.9 | 73.6 -> 77.6 | 0 -> 0 |
| FLASH | 2048 Novice | 4 | 3.5 | -0.10 s | 1794 -> 1656 | 0 -> 0 | 105.5, 102.6, 99.8 | 106.6, 102.2, 97.7 | 97.1 -> 95.2 | 0 -> 0 |
| FLASH | HD Ace | 16 | 4.6 | -0.10 s | 2340 -> 2298 | 6 -> 1 | 89.7, 84.5, 79.5 | 87.2, 81.9, 77.2 | 74.1 -> 75.2 | 2 -> 2 |
| FLASH | HD Novice | 16 | 2.8 | -0.10 s | 16242 -> 15879 | 0 -> 0 | 92.0, 89.0, 83.1 | 90.3, 84.3, 79.2 | 76.0 -> 71.5 | 0 -> 1 |
| FLASH | Omega Ace | 4 | 3.8 | +0.00 s | 526 -> 498 | 1 -> 1 | 93.5, 89.4, 80.0 | 92.4, 88.7, 86.2 | 79.8 -> 86.0 | 0 -> 0 |
| FLASH | Omega Novice | 4 | 3.0 | -0.10 s | 4116 -> 4003 | 0 -> 0 | 93.7, 86.0, 80.4 | 91.5, 83.0, 78.3 | 74.6 -> 72.7 | 0 -> 0 |
| FLASH | Pulse Ace | 47 | 0.9 | +0.00 s | 9462 -> 9139 | 36 -> 45 | 86.1, 79.2, 75.4 | 86.3, 78.7, 75.6 | 70.8 -> 70.4 | 6 -> 9 |
| FLASH | Pulse Novice | 47 | 0.5 | +0.00 s | 102245 -> 101318 | 71 -> 58 | 84.9, 73.9, 63.9 | 84.4, 73.0, 62.6 | 51.6 -> 50.9 | 11 -> 15 |
| FLASH | Pure Ace | 3 | 2.0 | +0.00 s | 743 -> 870 | 0 -> 0 | 78.3, 73.0, 63.4 | 76.6, 64.1, 59.6 | 53.2 -> 55.5 | 3 -> 1 |
| FLASH | Pure Novice | 3 | 0.7 | +0.00 s | 535 -> 533 | 0 -> 0 | 88.8, 86.6, 84.6 | 88.3, 86.3, 84.5 | 84.5 -> 83.4 | 0 -> 0 |
| RAPIER | 2048 Ace | 4 | 8.5 | -0.20 s | 545 -> 549 | 0 -> 0 | 92.4, 85.0, 88.8 | 87.6, 84.6, 74.8 | 74.6 -> 68.1 | 1 -> 1 |
| RAPIER | 2048 Novice | 4 | 3.5 | +0.00 s | 2725 -> 2845 | 0 -> 0 | 103.8, 98.4, 91.0 | 101.6, 95.2, 87.0 | 84.4 -> 78.9 | 0 -> 0 |
| RAPIER | HD Ace | 16 | 3.9 | -0.10 s | 3401 -> 3656 | 1 -> 1 | 89.9, 85.1, 82.0 | 89.7, 84.4, 80.3 | 79.1 -> 78.4 | 2 -> 2 |
| RAPIER | HD Novice | 16 | 3.1 | -0.20 s | 31623 -> 31318 | 6 -> 6 | 88.2, 77.5, 66.2 | 85.0, 75.2, 64.9 | 52.0 -> 50.3 | 2 -> 3 |
| RAPIER | Omega Ace | 4 | 3.2 | -0.10 s | 894 -> 735 | 2 -> 0 | 89.4, 83.1, 77.6 | 91.7, 83.8, 76.3 | 75.1 -> 74.6 | 0 -> 0 |
| RAPIER | Omega Novice | 4 | 2.8 | -0.10 s | 6569 -> 5684 | 0 -> 1 | 89.3, 80.8, 72.0 | 91.8, 81.5, 73.1 | 61.0 -> 63.2 | 0 -> 0 |
| RAPIER | Pulse Ace | 47 | 0.8 | +0.00 s | 13943 -> 13800 | 46 -> 46 | 85.4, 76.9, 74.9 | 84.8, 76.9, 74.8 | 70.5 -> 70.2 | 3 -> 6 |
| RAPIER | Pulse Novice | 47 | 0.5 | +0.00 s | 118769 -> 116941 | 31 -> 32 | 84.4, 71.5, 59.9 | 83.9, 71.5, 59.8 | 46.0 -> 46.7 | 36 -> 33 |
| RAPIER | Pure Ace | 4 | 2.2 | +0.00 s | 1792 -> 1572 | 1 -> 1 | 75.9, 66.5, 59.4 | 78.7, 72.7, 65.8 | 56.3 -> 54.4 | 0 -> 2 |
| RAPIER | Pure Novice | 3 | 0.3 | +0.00 s | 677 -> 713 | 1 -> 1 | 82.8, 77.7, 75.7 | 88.5, 83.4, 81.1 | 73.7 -> 78.8 | 0 -> 0 |

The 2026-10-19 whole races at VENOM (the class now on) gave the same picture:
lap change under 0.1 s on 33 of 38 cells, Pulse Ace wrecks 2 -> 6 over 48
races and Pure Ace 1 -> 4 over 16, none of Pure's inside a stint or its 3 s
tail.

**Cross-title.** Each title was measured on its own tables and physics and the
same rule decides it, so the rule is **ported** to all five titles with its
own sweep each (the per-title table above): Pulse 12 circuits, HD 4, Pure,
Omega and 2048 on their default circuit. `an_opponent_flies_its_autopilot_below_rapier_only`
pinned the rule on all five at the four classes (now
`an_opponent_flies_its_autopilot_by_class_and_difficulty`). 2048 and Omega agree (VENOM and FLASH
faster with walls down; RAPIER Ace walls up on both, 2048's rescues 0 -> 4).
The original's 2048 and Omega player driver steers with the pilot assist's
gains, unread, so the opponents' controller flies it there as for the player.
PHANTOM is unmeasured on Pure, Omega and 2048; it is off there by the rule.

**What the original does with one, in an Eliminator** (the only mode it fires
one): `Autopilot_Fire` (`0x088613bc`) sets bit `0x800` and the timer at
`craft+0x148` with no player gate, and `Autopilot_Update` (`0x08861404`)
counts it down; the disengage line and the hum are behind `entity+0x368 == 0`,
the player. What changes the driving is the blend `craft+0x1d4`, and the
only direct float store to it in `BOOT.BIN` is `Ship_InitCraft`
(`0x08849564`); its setter from bit `0x800` is not found. An opponent's
`craft+0x3c` is already its own `"AI input %d"` record. So for an opponent
the effect is still unread: a clean negative at those addresses, no rename.
Confidence 80 that `Autopilot_Fire` has no player gate (decompile only).

### The `13_Track` jump, flown tick by tick (2026-10-13)

`the_jump_flown_tick_by_tick` in `crates/raceplay/tests/novice_jump_ground_truth.rs`
logs every tick of each craft's first pass over line indices 10-70:
- velocity along the line's tangent, sideways and vertically;
- the forward-axis speed the earlier passes logged;
- attitude, ground contact and wall contact.

`the_far_lip_face` casts rays at the gap. Both are `OAG_SWEEP` sweeps.

**The gap is plain and level; no map error.**
- The near floor ends at line index 18-19, y 17.68.
- The far floor resumes at 49-50, y 17.92. The racing line runs about three
  units above both.
- Below is an authored `Reset` floor at y -4.07.
- The far road's front face is `Wall`-tagged, with normal (0.99, 0.11, 0), from
  y 15.2 to 17.7. Nothing stands proud of the far road.
- The gap is about 45 units long, and the approach climbs at about 6.8
  degrees.

**Along-track speed survives the flight.** Slot 3 of the parked field:

| tick | line idx | grounded | along the line | vertical | forward-axis speed | above the line |
| --- | --- | --- | --- | --- | --- | --- |
| 1655 | 10 | 1.0 | 95.27 | +11.37 | 95.29 | +1.11 |
| 1661 | 16 | 0.5 | 94.22 | +11.25 | 94.41 | +1.31 |
| 1667 | 22 | 0.0 | 91.41 | +5.07 | 91.79 | +2.02 |
| 1678 | 33 | 0.0 | 89.61 | -11.76 | 88.91 | +1.60 |
| 1689 | 44 | 0.0 | 86.32 | -27.35 | 86.54 | -2.21 |
| 1690 | 45 | 0.0 | -20.64 | -16.48 | -20.55 | -2.74, wall contact |

The forward-axis speed and the speed along the line agree to within 1 %. Air
drag costs about 5 u/s across the gap. Neither eats the progress: the craft
covers about 1.5 line units a tick at 90 u/s. What fails is **height**:
- Airborne the craft accelerates at `-95 - 0.25 * v_y` u/s²: VENOM's
  `flight_gravity` 95 (mass 1) and the vertical damping
  ([engine.md](../ghidra/functions/psp-pulse-usa/engine.md)).
- At 92 u/s it reaches the far face 2.7 units below the line, so its hull hits
  the face and the velocity reverses.

Across the field:

| slot | liftoff (u/s) | above the line at the far face |
| --- | --- | --- |
| 3 | 91.8 | -2.74, falls |
| 6 | 103.9 | -0.32, clears |
| 5 | 106.8 | -0.10, clears |
| 4 | 109.0 | +0.37, clears |
| 2, 7, 1 | 143-170 | +3.0 to +4.0, clear |

The lone Novice craft on this project's driver lifts off at 109 and clears too.
So this engine's threshold is about 100 u/s. **`flight_gravity` is knife-edge
here:**
- scaled by `0.85` (where the PS2 reading puts the class scale, see
  [craft-update.md](../ghidra/functions/ps2-pulse-eu/craft-update.md)), the
  pre-port field still made 254 respawns;
- scaled by `0.80`, none.

The PSP reading of that lane is register-level at confidence 90 and was not
moved. Re-read for this pass (`0x08849b30`-`0x08849bcc`), it says the same:
- `C600 = (+0xf8, +0xfc)`, `C610 = (table, viim 1)`, then the mass, then
  `(grounded, vocp grounded)`;
- so the class scale rides the grounded lane, and a craft in the air falls at
  `flight_gravity` exactly, as this engine does. What the original's craft does over this gap (liftoff speed, flight
time, drop) is what can move it.

**More than one human keeps this project's driver, logged.** The game has no
second human in a race today (`World::human_slots` is slot 0 outside tests and
the headless simulator). The original field's slot, place and rubber-band
handling with several humans is unread, so `ai_choice` declines
(`Reason::MultipleHumans`) until it is answered. The simulation side is ready
since 2026-10-13, **chosen, not measured, no confidence score**: the round robin
takes every active craft nobody flies (`original_ai_begin_tick`), and the rubber
band, `PosBalancing` and Pure's zone multiplier read the best-placed person
(`RaceSim::rubber_band_reference`, lowest slot on a tie) where the original reads
its one player (`AiManager_SnapshotRacers`, `0x088352c0`, refreshes the single
player record `DAT_08b34410`/`DAT_08b34418` the thrust law reads, confidence per
[ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md)). What stays open: `use_original_ai`'s grid numbers assume the
person is slot 0, and no capture shows the original's field with two players.

**The speed plan is learned only when something reads it (2026-10-13).** This
project's driver follows a speed plan (`oag_ai::plan`), and the original driver
reads none. `Race::start` no longer learns it: the head of `Race::tick` does
(`SimRace::ensure_speed_plans`), when an opponent flies this project's driver
(`--ai ours`, a fallback, several humans) or when this project's driver is the
player's autopilot (`--autopilot-skill`, `--autopilot-pilot`), and `SimRace::speed_plan` and `SimRace::plan_of` learn it
first, so a reader never sees a plan missing that used to be there. (Until
2026-10-14 `start` learned it at once, which made every race-starting test pay
for it: see the test-data budget in `docs/architecture/workspace-layout.md`.) A
test shows the plans are the same whether asked for before the first tick or at
it.

**Off the frame thread (2026-10-31).** A menu launch calls `SimRace::begin_speed_plans`
once the race is fully set up (after `ai_choice::apply`): the plans are learned by
the same function (`speed_plan::learn_speed_plans`) on a copy of the simulation on a
`speed-plans` thread, the hand-over from the loading screen waits for
`SimRace::speed_plans_ready`, and the first tick adopts them
(`ensure_speed_plans`, 25 us). Callers that build a race another
way (headless, `--race`, tests, a mid-race autopilot) keep the lazy path. Bit-identity:
`speed_plan_ground_truth::plans_learned_ahead_are_the_plans_the_first_tick_learns`
(Outpost 7, RAPIER: the ring plan, every slot's plan and 120 ticks of state hashes
equal). Measured in `docs/rendering/frame-thread-cpu.md`.

**Started on the race-load thread, overlapped (2026-10-31, `speed-plan-overlap`).**
On a forked circuit the job starts as soon as the circuit is read: the race-load
thread runs `Race::start` (natively too, as the web worker always did) and
`SimRace::begin_speed_plans_ahead`, so the plans learn beside the scene build and its
warm-up instead of after them. Only where this project's driver will fly
(`PlansAhead`, chosen in `Session::launch_race`): a race the original's driver
flies reads no plan, on a fork either. A circuit without a fork waits for the
launch's own `begin_speed_plans`, which knows whether anything reads them. Not for
a launch whose seats or race are changed afterwards: split seating or a network
host's race. The job is keyed on its **plan inputs**
(`speed_plan::PlanInputs`: per grid slot the handling, the physics state, the line
index, active and person-flown), no longer the state hash, which the launch's
setters move without touching a plan: a mod event's pilot writes `driver.pilot`,
the original driver only decides whether a plan is read. The hand-over's
`begin_speed_plans` keeps a job that still fits and starts a new one when an input
moved (a second person seated), so the relearn stays behind the loading screen; the
first-tick relearn and its warning remain only for a race changed after the
hand-over. `tests::speed_plan_overlap::a_job_started_on_the_load_thread_survives_the_launch`
runs the menus' setters over an early job.

The learner itself runs in three stages (`speed_plan::learn_speed_plans`): the
ring plan (it picks the reference); then every route's plan and every other hull's
ring copy at once, a thread each (neither reads the other); then every hull's copy
of each route plan, which needs that route's plan. Until then the routes were
learned one after another and the hulls after them. Results are written back in
route and hull order; `tests::speed_plan_overlap` checks the overlapped learner
equal to the serial one (every plan, the reference, `ship_plan`, `plan_steps`) on
Pulse `07_Track` and 2048 `altima` RAPIER. **A fork
learns them for this project's driver alone** (2026-12-25): its coin offers a
route only if the plan verified, while the original's driver is offered every
route ([who is offered which route](#who-is-offered-which-route-2026-12-25)).
For our driver the cost stays on forked circuits (Pulse `05_Track`,
`07_Track` and others); learning a route's plan on its driven stretch
only was measured and not adopted ([below](#a-routes-plan-learned-on-its-driven-stretch-only-built-measured-not-adopted-2026-10-31)). Release start (`--race --ticks 1`, load 10 to
20, three runs each), `--ai ours` (the old cost) against `--ai original`:
Pulse `16_Track` 2.4 to 2.9 s against 0.65 s, HD's default track 6.7 to 8.1 s
against 1.5 s.

### HD: the same driver, five gated branches (2026-10-12)

HD's opponent is Pulse's: every function above has an HD counterpart with
Pulse's constants bit for bit and its driver fields `0x30` further in
([ps3-hdfury-eu/ai-controls.md](../ghidra/functions/ps3-hdfury-eu/ai-controls.md)).
Its thrust law was reproduced on **83 RPCS3 samples at two levels** (a Fury
campaign cell, the player parked; worst residual `0`), and the rail fires on
every opponent. What HD adds, each carried as data in
`oag_hd::race::ORIGINAL_DRIVER` and read by `original::Laws`:

| Branch | HD | Pulse | Live |
| --- | --- | --- | --- |
| A finished racer's formation spacing | `75` | `50` | read |
| A finished racer's slot, start and end | `8 - place` | wander continues | read |
| `WhenBehind` in an Eliminator | left out | subtracted | read |
| The round robin's first racer | `1` | `0` | read |
| The lookahead time, near the line | halved on Ubermall forward (Phantom) outside lap distance `[250, 4600]` and on Amphiseum reversed outside `[400, 5400]` | never | the lap distance is measured; the gate read |

The Zone Battle override (`Input` rows) and rail gap are ported
(`oag_ai::original::Field::set_zone_battle`). Not ported, named: the Eliminator spin block, the
split-screen multiplier, several humans' reference craft. HD's campaign
skill comes off the circuit's own `stats.xml` in HD's archives, as the
executable's `AI_ResolveSkillScale` reads it: the Fury cell `grid8_3_1` gives
`-0.07` at Easy and `3.48` at Hard, the values the capture logged. On the
disc (`crates/raceplay/tests/hd_original_ai_ground_truth.rs`) the law reads the
capture's `54.51` (the reference racer), `81.21` and `27.81` (the stops at
Easy) and `104.58` (the upper stop at Hard), and the field laps Talon's
Junction with no respawn and no wall contact. Omega flies the same laws in its
HD-lineage modes plus a search coin of its own,
[below](#omega-hds-laws-and-a-coin-of-its-own-2026-10-12).

### The driver's tables follow the craft's title (2026-12-12)

The loader reads the original driver's tables (`AIRaceStats*`, `AIControlStats`, the laws' `PI_Track` lookup) from the **craft's** archive under the **craft's** title, as weapon sources follow the craft (ADR-0112); the racing line it flies stays the circuit's. A Pure circuit raced with Pulse craft (the Pure campaign in Pulse, any foreign-circuit race) so reads Pulse's per-class files and flies the original driver. Before, it asked Pulse's archive for Pure's single `AIRaceStats.xml`, missed, and kept this project's driver. The reverse (Pure craft on a Pulse circuit) is read from the code, not run: Pure's legacy block wants the circuit directory's `stats.xml` from the craft's archive, which Pure's disc does not hold for a Pulse circuit, so it would report `did not read` and keep ours. Pulse craft, weapons off, 8 seeds, Elite, seven opponents (`recommit_board`, mean per run, original/ours): Sebenco Climb wall ticks 5.5/10.0, lap 45.3/47.7 s, craft-contact shield lost 4.4/12.4; Chenghou 1.0/8.6, 50.7/44.4 s, 5.4/5.9; Blue Ridge 60.5/160.4, 44.8/43.6 s, 4.6/7.1. No eliminations and no respawns either way. The 16-seed before/after board and the other two-title pairs: [Pulse's craft on Pure's circuits](#pulses-craft-on-pures-circuits-fly-pulses-driver-2026-12-12).

### Pure: a sibling driver (2026-10-12)

Pure's opponent is the earlier design Pulse grew out of, not Pulse's with branches
([psp-pure-usa/ai-controls.md](../ghidra/functions/psp-pure-usa/ai-controls.md)). The
steering law, the lookahead, the lane-point helpers, the lane bumps, the fork coin and
the rail's gates are Pulse's to the constant. What differs:

| Piece | Pure | Pulse |
| --- | --- | --- |
| Which stats | the legacy block: `StartStats` cruise band, `ZoningStats`, `FatigueStats`, `GridSpread` | `PosBalancing`, `RubberBanding`, `SkillScale`, `AIPackSwapping` |
| Thrust | a cruise speed per grid slot drawn once at load in `[NormalRaceSpeedMin, Max]`, times a speed tweak, times one field-wide zone multiplier, times fatigue, blended toward `StartSpeed` during the launch | `AIThrust[player's place]` plus a formation gap and the rubber band |
| Player coupling | the zone multiplier (the nearest opponent's gap to the player, `LeadZone` when the player leads) and the fatigue window (own gap) | the player's place and the field-wide gap |
| Lane | one current lane, moved by a second-order bang-bang (`+/-0.0008` a frame, times a smoothed speed scale), read by the steering and the rail alike; measured on 209 of 209 live calls | an 80-slot ring |
| Planner | Pulse's two bumps and search; code to score the other craft and track objects that lands nothing (a negative weight the bump refuses, and an object list that reads `0` entries); no contact push, no band | contact push, band |
| Rail | **position only**; the velocity turn is computed and dropped | position and velocity |
| Update rate | every opponent, every frame (the snapshot sets every racer's round-robin byte), measured | one driver a frame, period eight |
| Floors | thrust at least `35`, `x 0.7` under a craft flag | the speed floor only |
| Pitch | Pulse's, faded out between `1030` and `1180` units off the line | - |
| Forks | the same coin, held 2 s | held to the merge |
| Difficulty | no `SkillScale`, no pack shuffle, no difficulty row in a Single Race; the per-track speed tweak instead | both |

**Measured** (2026-10-12, PPSSPP, Vineta K, Venom and Vector, the player parked):
the throttle law reproduced on 1,688 of 1,689 opponent samples, the zone multiplier on
633 frames, the switch byte `0` in every sample. The speed tweak is not in
`AIRaceStats.xml` at all: it is drawn from each track's own `stats.xml`
(`<AIStats><VenomTweak Min Max/>`), about `0.8` on the shipped files, so a Pure
opponent cruises at roughly four fifths of its `NormalRaceSpeed` band.

**Built and flown in Pure's campaign** (2026-10-12): `oag_tables::pure_ai_stats`,
`oag_ai::original::cruise` and `oag_ai::original::sibling` (the ringless planner,
`Field::cruising`, `Field::end_tick`, Pure's `Ai_Update` every frame), selected by
`oag_pure::race::ORIGINAL_DRIVER` (`AiTables::LegacyBlock`, a position-only rail, the
pitch fade). A Pure campaign event's launch switches it on; every other mode keeps this
project's driver. On the disc (`pure_original_ai_ground_truth.rs`) the field launches at
each slot's `StartSpeed` and finishes Vineta K and Chenghou Project (Venom) with the
player parked, no respawn, shield `100` at every lap and at the end. **Chosen, not
measured**: the two `rand()` draws from the seeded generator, the `driver+0x80` flag
never set (its craft state is unread), the zone multiplier written after this engine's
step for the next tick. Not built: the 2 s fork hold (no title's original field
chooses its own forks here).

### 2048: HD's driver, four laws of its own, flown (2026-10-12)

2048's opponent is HD's, function for function and constant for constant
([vita-2048-eu-v104/ai-controls.md](../ghidra/functions/vita-2048-eu-v104/ai-controls.md)),
with HD's four thrust and wander branches. What 2048 adds is keyed on the game
mode's lineage (`Ai_Construct` stores `GameMode_IsHdLineage()` at `driver+0x98`),
and every 2048 campaign event is a mode of 2048's own lineage:

| Piece | A 2048 event | HD (and 2048 in an HD-lineage mode) | Live |
| --- | --- | --- | --- |
| When the thrust law, speed floor and lane choice run | every opponent, every tick | one racer a tick, the round robin | measured, 308 of 308 flagged |
| Class tables | `AIRaceStats_<class>2048.xml`, `AIControlStats2048.xml` (equal to the base set) | the base set | measured (record address) |
| Skill | the event's `M_SKILLSCALE`, `2.0` when empty | the circuit's `stats.xml` | measured, `1.0` on "2048 - Event 4" |
| AI level (pack shuffle) | `1`, every event | the cell's rung | measured |
| Ring rate | `0.001 + 0.00065 (1 - (1 - c)^2)`, `c` the larger of the event's two AI skills, `0.00165` at their default `1.0` | `0.001` | measured |
| Lane search | two passes ordered by a per-driver coin, redrawn on `rand() % 200 == 1`; up through candidate `8` | up, then down | read |
| Preferred lane | also `1 - chosen^2` on the chosen side when the choice scores above `0.5` | the `rand() % 400` draw only | read |
| Weapon-pad tracking and weapon avoidance in the planner | yes, tuned by the same two skills | none | read, **not ported** |

The thrust law reproduced on **528 of 528 Vita3K samples** at skill `1.0` (the
event's own) and `3.0` (written into the running event), worst residual
`0.00049`, once two things are known: the samples need the race time one 30 fps
frame back (why is not settled: a lagged clock, or every stop landing between the
clock's increment and the AI update), and drivers updated before the reference racer
read its spread from the tick before. Ported as `oag_ai::original::Laws` fields (`every_tick`,
`event_ring_rate`, `coin_ordered_search`, `preferred_follows_choice`) carried by
`oag_2048::race::ORIGINAL_DRIVER`, whose `event_ai` defaults
(`oag_title::original_driver::EventAi`) resolve an event's values; **2048's campaign flies it**. On the disc
(`crates/raceplay/tests/vita_2048_original_ai_ground_truth.rs`) the reference racer reads
the capture's `63.0` and `74.0`, and the field finishes a race on nine of the ten
circuits with the player parked (Arena with up to three respawns a craft). Sol was
left out of that test because on 2026-10-12 every craft looped through respawns there,
under this project's driver too; that loop was closed later under this project's
driver ([Still open on `sol`](#still-open-on-sol)), and the original driver has not
been run on Sol since. Super Phantom events
fly it too since 2026-10-12 (the ten `S Phantom Challenge` races; the ten Speed Laps have no opponents; on
Square with the player parked 3 of 7 opponents respawn once in 120 s, the Flash race there has none) and Elimination events (2048's own Eliminator thrust law,
`0x81199800`, is unread) keep this project's driver. 2048 ticks at 30 fps and this
engine at 60 Hz, so the planner's per-call terms run twice as often a second: chosen,
not measured. Omega's executable carries the same laws under the same lineage
byte; its campaign launches HD-lineage modes only, so they are not wired there
([below](#omega-hds-laws-and-a-coin-of-its-own-2026-10-12)).

So the parts of Pure's `AIRaceStats.xml` this page used to read as Pure's model
(`PosBalancing`'s steep gradient, `TailZone`, `ShipSpacingVariation`) are the
`<NewStats>` half the shipped executable never selects, `<NewStats>`' fatigue rows
are not even stored, `MasterSpeedTweak` is parsed and dropped, and `ControllerPO` is
never parsed. The paragraph above that read Pulse as "the model Pulse cut down" holds
for the files, not for what Pure's opponents fly.

### Omega: HD's laws and a coin of its own (2026-10-12)

Omega's opponent is 2048's code carrying both lineages behind the byte
`driver+0xa0 = (mode id < 0x17)`
([ps4-omega-eu/ai-controls.md](../ghidra/functions/ps4-omega-eu/ai-controls.md),
static only: no PS4 emulator). Every cell of the HD-schema campaign this project
launches maps its `Mode` to a named id below `0x17`, so the campaign flies HD's
laws: HD's four branches, HD's halved lookahead on `05_Track` (Ubermall, Phantom)
and `20_Track` (Amphiseum reversed), the base `AIRaceStats` set, ring rate `0.001`.
One law is Omega's own: the lane search's coin (2048's search order and its
`1/200` redraw), drawn and read whatever the lineage, where HD has none. It is
`oag_omega::race::ORIGINAL_DRIVER`, and **Omega's campaign flies it**. On the disc
(`crates/raceplay/tests/omega_original_ai_ground_truth.rs`) the field finishes on
Vineta K, Talon's Junction, Ubermall (Phantom) and Amphiseum reversed with the
player parked and no respawn, and a cell's skill comes off its circuit's
`stats.xml` as HD's does. PS4 `rand()`'s width is chosen (HD's 30 bits), not
measured.

### The original driver's skill off a circuit that authors none (2026-12-12)

The driver's skill follows the same source as its tables, the craft's title
(`crates/raceplay/src/load/sim.rs`, `Title::race::ambient_skill_from_circuit`). Pulse's
`AI_ResolveSkillScale` takes it from the circuit's `stats.xml` `SkillLevels` block; a file
without the block leaves `TrackStats_ParseElement`'s pre-parse default, `1.0`, `2.0`, `3.0` for
Easy, Medium, Hard (confidence 85, `docs/formats/race-setup.md`). Pure's circuits author none,
and the original never raced Pulse craft on them, so the curve there is this project's.

**Pulse craft on a circuit that authors no curve race the craft title's own median curve**
(chosen, 2026-12-12): each class's median `SkillScaleValue` at each rung over every race circuit
the craft's title declares, read off its disc at load (`oag_tables::track_stats::median_skill_curves`,
`load::track_stats::own_median_curves`; 24 files on Pulse PSP, forward and reversed). Pulse's
curves are per circuit and per class and swing widely, so no one circuit stands in; the flat
`1/2/3` default ignored the class, and Pulse's Phantom curves sit far below its Venom ones:

| Class | Pulse's own circuits, Easy | Medium | Hard | Median raced on Pure's circuits |
| --- | --- | --- | --- | --- |
| Venom | -1.8 .. 1.2 | 0.2 .. 2.4 | 1.8 .. 4.3 | 0.50 / 1.95 / 3.00 |
| Phantom | -7.4 .. -1.4 | -5.0 .. 2.8 | -3.5 .. 3.3 | -3.35 / -0.50 / 2.00 |

Pulse's own campaign races its cells inside the same bands: the cell positions (`skillEasy`,
`skill`, `skillHard`) resolved on each cell's circuit give medians of Venom 0.96 / 1.81 / 2.72 and
Phantom -2.10 / -0.39 / 1.59 over its race, tournament and head-to-head cells. A circuit that
authors its curve, every Pulse one, is untouched: state hashes after 3,000 ticks on `05_Track`
and `01_Track`, Venom and Phantom, Novice and Ace, are bit-identical to the tree before.
HD, 2048 and Omega craft keep `2.0`: their own skill was measured without the file.
`crates/raceplay/tests/pure_novice_skill_ground_truth.rs` holds each rung on Sebenco Climb inside
Pulse's band for Venom and Phantom (the flat default put Phantom Easy at `1.0`, above every Pulse
circuit's).

### A mod campaign's rung reaches the original driver's skill (2026-12-12)

**Before, the Cell Selection rung never reached the original driver's skill on a mod campaign
event** whose cell resolves no skill: every event of the Pure campaign in Pulse (cross-disc, so
`resolve_campaign_ai_skill_scale` is skipped, and its cells author no `skill`). The driver then
read the load's ambient skill at the player's `[ai] difficulty`, Elite by default, so skill `3.0`
on a Pure circuit at every rung; the rung moved only the pack shuffle's level and the shield pools.
Now such an event races at its own rung, else the screen's
(`oag_game::app::session::load::mod_event_difficulty`): Easy is Novice, Medium Skilled, Hard Ace,
read back as the ambient skill at Easy, Medium, Hard.

**Measured (2026-12-12, `crates/raceplay/tests/pure_campaign_difficulty_board.rs`, 3 seeds, 2
laps, weaponless).** The reference is a ghost: one Pulse craft flown by this project's driver at
Ace, alone (the lone craft `race_ground_truth` benchmarks). On Pulse's circuits its lap sits on
the circuit's `RECORD` time-trial lap (`<RaceTimes>` over the time-trial laps): ratio 0.998-1.019
for Venom on `01`, `05`, `16`, `03`, 0.90-1.08 for Phantom. Pure's own gold time is not a
reference for Pulse craft (Pure craft, and Pure's time-trial lap count is unmeasured). In the
**racing** board the ghost flies the player's slot, so the rubber band sees a moving player; the
row is the ghost's finish behind the first opponent and its place:

| Circuit, class | Pulse craft, Easy | Medium | Hard |
| --- | --- | --- | --- |
| Pulse `01`/`05`/`16`/`03`, Venom (cell skill) | -5.8 .. -7.5 s, P1 | -4.3 .. -6.4 s, P1 | -3.2 .. -4.8 s, P1 |
| Pulse `01`/`05`/`16`/`03`, Phantom (cell skill) | -3.9 .. -7.2 s, P1 | -2.7 .. -5.4 s, P1 | -1.5 .. -4.0 s, P1 |
| Sebenco Climb Venom, before / after | +4.9 s, P6-P8 / +0.7 s, P2-P3 | +4.5 s, P7 / +3.4 s, P6-P7 | +4.9 s, P6-P8 / same |
| Sebenco Climb Phantom, before / after | +6.7 s, P8 / +2.4 s, P4-P7 | +6.3 s, P8 / +4.3 s, P8 | +6.0 s, P8 / +5.5 s, P8 |
| Chenghou Project Venom, before / after | -3.3 s, P1 / -6.8 s, P1 | -3.0 s, P1 / -4.8 s, P1 | -2.5 s, P1 / same |
| Chenghou Project Phantom, before / after | +0.9 s, P3-P5 / -4.4 s, P1 | 0.0 s, P1-P3 / -1.6 s, P1 | +0.8 s, P1-P5 / +0.3 s, P1-P4 |
| Blue Ridge Venom, before / after | +1.1 s, P1-P3 / -2.2 s, P1 | +1.1 s, P1-P2 / +0.6 s, P1-P2 | +0.9 s, P2-P3 / same |
| Blue Ridge Phantom, before / after | +5.2 s, P8 / -0.7 s, P1 | +5.3 s, P8 / +2.2 s, P5-P6 | +5.5 s, P8 / +4.8 s, P8 |
| Citta Nuova V Venom, before / after | +5.6 s, P7-P8 / +0.9 s, P1-P4 | +3.2 s, P4-P8 / +2.9 s, P4-P8 | +4.9 s, P7 / same |
| Citta Nuova V Phantom, before / after | +7.5 s, P7-P8 / +1.6 s, P4-P5 | +6.7 s, P8 / +5.1 s, P8 | +7.4 s, P8 / +6.4 s, P8 |

"Before" is skill `3.0` at every rung (the default `[ai] difficulty`); "after" is the rung's
ambient skill on the median curve. Every rung now orders on every circuit, and Phantom Easy came
down most. **Still open**: Sebenco Climb and Citta Nuova V stay harder than any Pulse circuit at
every rung, Easy included (on Easy the ghost places 1st to 7th there, where it wins every Pulse
circuit's Easy by 3.9 s or more), and skill moves a Pure circuit's gap 3-5 points where the family offset is 12-15. Whether
the original driver flies those two circuits relatively fast or this project's ghost flies them
relatively slow is not settled: the Pure-craft ghost there is 5 % (Sebenco) and 15 % (Citta
Nuova) off Pure's gold, and Pulse Phantom on Pure geometry laps slower than Pure's own Phantom
under this project's driver. A curve fitted to close the gap would need skills below anything
Pulse authors, so none is.
`pure_novice_skill_ground_truth::a_pure_circuit_at_novice_leaves_the_reference_ghost_the_margin_pulses_own_circuits_do`
holds Chenghou Project, Phantom, at Novice: the ghost's margin over the field lies inside the
margins it holds on `01`, `05`, `16` and `03` at Novice (-8.35 to -4.37 s), widened by one
circuit's widest seed spread (0.85 s); it finishes 4.4 to 4.5 s clear, and 0.4 s clear on the
flat `1/2/3` default.

**The parked-player share.** With the player parked, every opponent leads it, so the rubber band
subtracts its most (`WhenBehind`) and the formation reads a player in eighth: on `05_Track` Venom
the parked field's best lap is +30 to +35 % off the ghost's lap, the racing field's +6 to +12 %;
on Sebenco Climb +0.5 to +8.5 % parked against -2 to -5 % racing. A parked-player board therefore
over-states the family offset (about 30 points against 12-15 racing).

### An original opponent never fired, and now does (2026-10-19)

**Measured, all five titles: an opponent flown by the original driver picked up
one weapon and held it to the flag.** Play reported campaign
opponents not using weapons. A race box race flies the same driver
(`oag_game::ai_choice`, "Which AI flies"), so it was the same there. Single
race, seed 1, player parked, 240 s, weapons on:

| Title | Original driver before: pickups / spends / opponent projectiles | After the fix and HD's per-trip LeachBeam drain (2026-10-19, morning) | After the absorb half and the Turbo gate (2026-10-19): pickups / spends / projectiles / Turbos | This project's driver, same tree |
| --- | --- | --- | --- | --- |
| Pulse | 7 / 0 / 0 | 34 / 27 / 244 | 35 / 28 / 187 / 5 | 32 / 26 / 130 / 4 |
| Pure | 8 / 1 / 0 | 33 / 26 / 38 | 39 / 32 / 26 / 6 | 23 / 16 / 21 / 2 |
| HD | 7 / 0 / 0 | 40 / 33 / 168 | 37 / 31 / 175 / 6 | 33 / 27 / 123 / 5 |
| 2048 | 8 / 1 / 0 | 60 / 54 / 291 | 51 / 46 / 267 / 9 | 36 / 29 / 131 / 7 |
| Omega | 8 / 1 / 0 | 31 / 24 / 156 | 25 / 18 / 117 / 1 | 18 / 11 / 61 / 0 |

"Turbos" counts rises of a craft's Turbo timer. The morning column was
re-measured on the same tree as the last two (2026-10-19, after
`seat1-camera-online`); its 2048 row reads 60 / 54 / 291 where the first
measurement read 58 / 52 / 288. Wrecks: 0 in every cell. A spend now includes
an absorb, so fewer projectiles with more spends is the absorb half turning
held forward weapons into energy.

The one spend in the "before" column is a Turbo, whose gate reads the
throttle and not the driver's noise. **Cause:** the original branch of
`Race::step_opponents` only called `oag_ai::Driver::locate`. `Driver::phase`
and the reflex advance in `Driver::drive` alone, so `phase` read `0` all race
on every opponent. Every weapon gate draws its roll from
`noise::roll(seed, phase, stream)`: `weapon_ai::WeaponAi::decide_for` for the
forward weapons, and `wants_to_drop` and `holds_fire`, which also read the
reflex. So each craft rolled one constant number all race, and that number
almost never came in under the fire chance. **Fix:** `Driver::attend`, called
after `locate`, advances the reflex, the phase and the provocation as `drive`
does. That the per-craft noise is the roll's source is this project's choice,
not measured; the fire law it feeds is the original's. Pinned by
`fire_law_inherit_ground_truth.rs` (each title's single race flown two minutes
under the original driver, 36 to 221 opponent projectiles) and by
`vita_2048_original_ai_ground_truth.rs`'s event walks, which now count what a
campaign field fires.

**The absorb half was ported, taken back out, and re-landed the same day**;
see [below](#the-absorb-half-re-landed).

**What wrecked them was the LeachBeam on HD, 2048 and Omega.** Fired by an
opponent, it emptied a shield of 93 to 130 in 94 to 119 ticks: this engine
drained at Pulse's per-tick rate, and those titles author `damage` 1.5 against
Pulse's 0.1. With the opponent beam off, the measured HD and 2048 readings
(`54.51`, `63`, `74`) held again, so for a few hours those titles' opponents
held the beam (chosen, 2026-10-19). The same day HD's own drain
was read: **once per ball trip** (0.3 to 1.0 s), not per tick
([weapons.md](../ghidra/functions/ps3-hdfury-eu/weapons.md), confidence 80).
`oag_title::weapons::LeachDrain::PerTrip` runs it on HD, and on 2048 and
Omega inherited; opponents fire the beam again. Wrecks in the 240 s run above:
0 on every title. A craft another opponent's weapons destroy still happens
(2048 Event 4-1, two Plasma hits), and the 2048 event walks accept a wreck in
place of a finish.

### The absorb half, re-landed

`WeaponAi_DecideFireOrAbsorb`'s absorb half
([weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#the-absorb-half-re-landed-2026-10-19))
was ported and reverted on 2026-10-19 because it moved 11 lone-craft cells
and its cadence was open. The cadence is read (every world step, confidence
85), and the Turbo gate below is fixed first. Measured with both in, against
the Turbo gate alone:

- **Lone cells** (`ai_clean_lap_gate`): a lone craft absorbs the Rocket it
  cannot aim. The noise schedule is one per slot, so the absorb lands on the
  same tick (1994, 4250 or 4928) on most circuits: the moved cells are one
  schedule, not independent samples. `14_Track` PHANTOM survives on the
  energy: per-lap shield at laps 2 and 6 110 and 65 against 99 and 37 without
  it, end-of-run shield 17.5 against 0. `02_Track` FLASH (contact 266 to 306)
  and `06_Track` RAPIER (43 to 95) take a Turbo, fire it with no wall for 600
  and 3,400 ticks, and scrape later in a run that has diverged.
- **de Konstruct field**, seeds 4-23, four classes, both layouts, 160 races:
  destroyed 112 (main) to 65; non-Turbo spends 2,097 to 2,737. Forward lip
  stops (samples 200-212) per million craft-ticks alive: main 45.0, the Turbo
  gate alone 42.8, with absorb 51.5. Of the extra stops, none follows a Turbo
  or a weapon blow. **Absorbed energy keeps shields over the roll floor**:
  barrel rolls 1,380 to 1,706, and lip stops within four seconds of a roll 192
  to 245, about half the increase. The roll policy is this project's
  (`Driver::wants_to_roll`). The rest of the increase is not attributed. The
  05 PHANTOM field bound of `ai_dekonstruct_symptoms_ground_truth` went 4 to 6
  on it.

### Opponents raise a held Shield

Since 2026-11-30 (`ai-shield-fire`) a held Shield goes through the same decision as a forward
weapon on `WeaponAi_ScoreShield`'s setup (`oag_ai::weapon_ai::Setup::Shield`): fire index `2`,
the player ahead or behind picking `useAgainstPlayer`, no path test, and the absorb index from
the craft's own shield tiers alone. Before, every opponent absorbed a Shield on the tick it got
one and none was ever raised. The law, the live heap read behind the index and HD's identical
setup are on [weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#the-shield-setup-read-live-2026-11-30)
and [weapon-ai-fire.md](../ghidra/functions/ps3-hdfury-eu/weapon-ai-fire.md#the-per-weapon-setups-and-the-shield-read-2026-11-30).

Measured with `opponent_fire_ground_truth::sweep_opponent_shields` (player parked, the original
driver flying the field, Venom, seeds 1 to 24, `OAG_SWEEP=1 OAG_SWEEP_MODE=single|eliminator
OAG_SWEEP_SOURCE=<image> OAG_SWEEP_OUT=<file>`), medians before and after:

| Race | Shields raised | Pickups granted | Of them Shields | Craft-s holding a Shield | Opponent shield per lap | Opponent shield at the end | Ticks to the result |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Pulse single race, 2 min | 0 -> 5 | 30 -> 35 | 0 -> 6 | 0 -> 42.5 | 84.8 -> 81.8 | 71.1 -> 66.2 | - |
| HD single race, 2 min | 0 -> 4 | 21 -> 25 | 0 -> 5.5 | 0 -> 76.6 | 86.4 -> 86.2 | 83.1 -> 76.5 | - |
| Pulse Eliminator, five kills | 0 -> 0 | 53.5 -> 53.5 | 0 | 0 | 64.5 -> 64.5 | 43.4 -> 43.4 | 8403 -> 8403 |
| HD score Eliminator | 36 -> 36 (absorbs on the Shield) | 85.5 -> 85.5 | 0 | 0 | 65.3 -> 65.3 | 54.0 -> 54.0 | 20,960 -> 20,960 |

The grants did not rise: before, a Shield was granted and absorbed inside one tick, which a count
taken after the tick never sees, so the "before" column misses about five a race. The shield falls
because an absorbed Shield paid energy into the pool and a held or raised one does not. No
opponent was granted a Shield in any of the 48 Eliminators, which is why neither moved;
`hd_eliminator_hud_ground_truth::sweep_race_length` (seeds 1 to 12, Novice) reads median end 32,720
ticks, 11 laps, per-lap shield 81.7 and end-of-run shield 74.9 before and after alike.
`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` (no opponents)
is all twelve clean before and after.

Since 2026-12-01 (`ai-heap-wire`) the index `2` is for slots 3 to 7 only, and those slots also
get the forward setup's `+2` with nobody inside 100 ahead; slots 1 and 2 read the two heap words
zero, as the original's racers 0 and 1 do, and never raise a held Shield outside an Eliminator.
Pulse single race, seeds 1 to 96: a forward weapon held 8.18 s a spend becomes 7.24 s, Shields
raised a race 4.89 to 3.43, opponent shield per lap 78.7 to 80.6 and at the end of the run 69.7
to 71.1; the Eliminator's median ticks to five kills 6943 to 6534. Tables:
[weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#wired-per-slot-2026-12-01).

### Chenghou Project: a slow craft falls off the start-line crest

**No longer happens (2026-12-25).** The same race puts no craft back more than once, on the code before
this day's changes too, so some change since took the field past it; which one was not looked for.
Its cause was never read. If it returns, the third fall puts the craft past the crest
([The third fall at one place](#the-third-fall-at-one-place-2026-12-25)). The test is back to two
put-backs a craft. As found:

Found 2026-11-30 (`ai-shield-fire`) in `pure_original_ai_ground_truth::the_field_finishes_chenghou_project`
(Pure USA, Venom, seed 1, the original driver). Once opponents raise a held Shield the field differs,
and slot 6 enters a loop in lap 3: from tick 11363 to 14219 it is rescued seven times, one every
~475 ticks. Each time it climbs past the start line at speed ~60 (Venom cruises far faster) holding
a Disruptor, crests at line index ~0 to 30 (`y` about 79), drops off at ~70 (`y` 15, speed 112 to
114) and is put back at ~3124, behind the climb, so it repeats. No Shield runs on it. On main the
same craft respawns twice. Why it is that slow up the climb, and why the rescue point re-feeds the
same fall, is not read. The test allows the seven until it is fixed.

### The Turbo gate reads the plan

**The original's AI has no Turbo gate**: `WeaponAi_ScoreTurbo`,
`Weapon_RequestFire` case 4 and `Turbo_Fire` test nothing about the track, and
the decision fires the Turbo on its roll alone
([weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#the-turbo-has-no-gate-in-the-original)).
This project's driver brakes for what it follows and cannot lift off a boost,
so ours keeps one, **chosen, not measured**.

**What was wrong with it.** It asked the corner model at `speed * 2.2` with no
plan and no yaw ceiling. The boost adds thrust after the cap
(`T += Engine.turbo`, [engine.md](../ghidra/functions/psp-pulse-usa/engine.md)),
so a ratio says nothing at low speed: a lone Ace fired one a tick after a
respawn, at 8, checked 18 and peaked at 226. With absorb freeing slots, eight
lone cells took a Turbo and met a wall 30-100 ticks after firing it; the corner
model alone passed five of those eight.

**What it is now** (`oag_ai::Driver::affords_boost`): the peak is `speed +
220` (`TURBO_GAIN`); over the stretch that peak covers in the boost's time,
the followed plan's targets must all be at least the peak, at this hull's
share, **and** the corner model on this hull's yaw ceiling must allow it.
The original's field has no plan to follow, on a fork either since 2026-12-25,
so there the corner model decides alone, as it always did on a circuit without
a fork. Each alone failed: the plan's targets are unbounded where its search never
slowed (three Turbos on `03`, `04` and `16_Track` passed it and hit a wall
25-40 ticks later), and the corner model passed the five above.

**Chosen on 160 de Konstruct field races** (seeds 4-23, four classes, both
layouts, absorb in), counting a fired Turbo followed by wall contact within
168 ticks:

| Peak estimate, tail | Turbos fired | Followed by a wall | Craft-ticks holding a Turbo | Destroyed |
| --- | --- | --- | --- | --- |
| main (`speed * 2.2`, corner model only, no absorb) | 595 | 62 (10.4 %) | 1.25 M | 112 |
| `max(2.2 speed, speed + 220)`, +1 s | 49 | 38 | 7.42 M | 65 |
| `speed + 120`, none | 812 | 62 (7.6 %) | 0.96 M | 56 |
| `max(speed + 120, 220)`, none | 812 | 57 (7.0 %) | 0.95 M | 57 |
| `max(speed + 120, 220)`, +0.5 s | 683 | 56 (8.2 %) | 2.13 M | 75 |
| **`speed + 220`, none** | **619** | **28 (4.5 %)** | **2.54 M** | **65** |

A held Turbo the gate refuses is kept: the original never absorbs a Turbo
while healthy (`+0x34` stays 0), so the first row starves. The chosen row
fires as many Turbos as main, under half as many into a wall, and holds
one about twice as long. The 220 is measured on Pulse physics only; the other
titles run the same gate (`weapon-lineage.md`). Alone, without absorb: 484
Turbos, 29 followed by a wall, destroyed 112, and all 48 lone cells unchanged.

**No takeoff in the boosted stretch** (ours, added after the table above). The gate
also refuses while a takeoff run-up (`Line::takeoff_within`) lies inside the stretch the
peak covers in the boost's time, and the Turbo is held until the craft is past it. A
jump is cleared at the speed its run-up gives; on the website's no-disc circuit, with
`track_race::ship()`'s `turbo` at Pulse's `200`, an opponent fired its Turbo about 80
ticks before the jump's lip at 154 units a second, took off at 338 and flew far past the
landing. Test: `boost_tests::a_takeoff_inside_the_boosted_stretch_refuses_it`.

**No crest the boost flies off a turning road** (ours, chosen, not measured; 2026-12-07).
The corner model reads a crest as a bend to turn through, never one the craft leaves the
ground over. Out of the website circuit's vertical loop, it passed a Turbo fired at the
loop's foot (sample 1232, speed 164, peak 383, stretch 574): the gate's curvature was
0.00126 against a corner limit of 385.5. The lead-out climbs back to grade over a long
crest (climb angle easing at 0.0005-0.00075 radians per unit), and its road drifts 44
units sideways while it climbs. The craft left the road at sample 1301 at 322 units a
second. It flew straight on for 1.5 s while the road bent away under it, and it came
down beyond the wall: on 2 of 8 seeds (4 and 6). It did not happen at the field's
cruising 165, because 165² x 0.00075 = 20 is under the site ship's grounded gravity, 30.

`Line::flight_strays` walks the stretch every 5 units and reads each crest over 10-unit
chords. Where `speed² x crest` exceeds the hull's grounded gravity
(`normal_gravity`, scaled as `oag_physics::passive::gravity` scales it), the craft
launches along the chord it climbed. It falls at the hull's flight gravity and is
followed over the road segment under it. The gate refuses if, at any tick before it is
back down, the flight is further from the line than the line's corridor is wide. That is
the whole width, not one side's reach: Pulse's line runs along an edge of its corridor in
places (a reach of zero on one side). A per-side bound refused 38 of the 149 verdicts the
old gate passed on de Konstruct Black's field fixtures, all at samples 2437-2443, on
flights 0.1 to 15 units past the reach. With them, those fixtures lost two more craft and
05_Track PHANTOM's field took 8 respawns against 4. With the whole width, every board in
`opponent_weapons_ground_truth`, `ai_dekonstruct_black_ground_truth` and
`ai_dekonstruct_symptoms_ground_truth` (21 tests) prints byte-identical to the gate
without this rule. The site's flight comes down 74.5 units past its 12.8 reach.

A hop that lands on the road is no stray. Road that is not upright (a loop, held by its
magstrip) and a line with no corridor are not read. The hover spring's pull is left out,
so the launch test errs toward calling a crest left.

On the website circuit, 8 seeds x 3 craft x 2 minutes: falls go from 2/8 seeds to 0, and
ticks above 230 units a second from 466 to 219. Tests:
`boost_tests::a_boost_that_flies_a_crest_off_a_turning_road_is_refused` and
`a_crest_the_road_holds_or_lands_on_affords_the_boost`. Pulse's lone-craft ground truth
runs no weapons, so it cannot see this rule; the field fixtures above are the check.

**What it costs, and why it is asked last** (2026-12-25). A craft waiting with a Turbo asks
the gate every tick, and the flights are its dear part: up to 240 ticks of flight from every
crest that launches the craft, with 60 distances to the line in each. Asked before the plan
and the corner model, they took most of a tick wherever a crest lay ahead of a waiting
craft. On `03_Track` (Single Race, VENOM, Elite, eight craft, three laps) that is one place
a lap, dearer each lap because more craft hold a Turbo by then (two in lap 1, three in lap
2, four in lap 3): the step stuttered there on a PSP and a New 3DS. The tests are pure, so
the flights are followed only where all the others pass. On a desktop, the tick less
physics, driver and collision took 23 us on average in lap 1 and 109 us in the worst
second of lap 3; with the flights last that second takes 25 us, on the same state hashes.

### Still open, with the next address

- **Why our field closes into formation slower** than the original's, above:
  same law, same tables, so the craft's speed at a throttle or the line it
  holds. A capture logging an opponent's speed and lateral error against its
  throttle on both sides separates the two.
- **The steering and lane planner, live.** Log the lookahead sample and the lane
  ring at `Ai_ComputeControls`' entry and recompute the steer, as
  `scripts/psp-ai-thrust.py` does for the thrust.
- **How much of the line the rail holds**: NOP the `Body_SetPosition` `jal` at
  `0x088548dc` and log the lateral error.
- **`AI_ResolveSkillScale`'s campaign branch** has no live leg, and no
  campaign cell was captured: the comparison above is a Single Race.
- **`StartStats`** (`StartBoost[8]`): read at the launch
  ([ai-stats.md](../ghidra/functions/psp-pulse-usa/ai-stats.md#startboost8-has-a-consumer-the-ais-grade-3)),
  not part of this pass.
- **Replays do not record the mode.** ADR-0055 wants every input from outside
  `Race::tick` in the header; today only Time Trial and Speed Lap record, and
  neither has opponents, so no recording holds the original driver. Recording
  opponent races will need `(skill, level)` in `Header::options`, as the
  campaign tuning will.
- **The other titles.** HD, 2048 and Omega fly it, above; Pure's driver is a
  sibling, read and its throttle measured, [above](#pure-a-sibling-driver-2026-10-12).
  Each opted in through `RaceDefaults::original_opponent` once its own lane had
  read its driver.

## A craft with a pad meter

Only `Feisar2048\4` has one ([prototype-abilities.md](../ghidra/functions/vita-2048-eu-v104/prototype-abilities.md),
"The engine amount"): its engine runs from `-0.25` to `+0.25` around the file's
amount with the speed pads counted this lap. This project's driver does two
things about it. Both are ours, and neither gives it any grip or speed a person
flying that craft lacks.

- **It plans near the engine it has.** Its speed plan is built once per band of the
  pad count, at the band's top count (so with no pads it plans as if it had two) (up to 20, 50, 80 and 100 % of the cap) with the engine amount that
  band gives, and the driver reads the band it is in. The bands are **chosen, not
  measured**. A meter craft is not used as the field's reference plan.
- **It steers for speed pads** while its count is below the cap, pulling less the
  further round the lap it is (a count is only worth engine until the line), and
  not where the plan says a corner is near. **Chosen, not measured.**

Finishing places of each prototype as the one prototype in a field of seven
(the player's slot off), VENOM, default difficulty, 27 circuits, seeds 0 and 1,
300 s cap (2026-12-22). Not tuned:

| Prototype | Mean place of 7 | Wins | Placed 7th or lower | Unfinished at 300 s |
| --- | --- | --- | --- | --- |
| Qirex | 3.5 | 6 of 52 | 0 | 2 |
| AG Systems | 4.3 | 0 of 52 | 7 | 4 |
| Feisar | 6.4 | 1 of 52 | 36 | 2 |
| Auricom | 6.7 | 0 of 52 | 41 | 3 |
| Piranha | 7.0 | 0 of 52 | 51 | 51 |

**Piranha's row is from before this driver turned on the airbrakes**; its current board is in
"A craft that turns on its airbrakes". That craft's `auto_airbrakes` and `auto_thrust`, and AG Systems' `auto_airbrakes`, are a
person's only, in the original and here
([prototype-abilities.md](../ghidra/functions/vita-2048-eu-v104/prototype-abilities.md),
"`auto_airbrakes` and `auto_thrust`"), so no AI craft has them. All five, Piranha's included, are drawn as opponents.

**Omega: checked, applies.** Its `Feisar2048\4` authors the same `<SpeedPad>`
and the same engine expression, and both changes key on the craft's meter, not on
a title. The prototype draw is **not wired** there
([2048's grid](2048-grid-field.md#prototype-opponents)). No Omega race with one
was flown (2026-12-22).

**The AI's weapon choices against the prototypes' abilities** were read through
(2026-12-22) and nothing plays clearly wrong: an absorb by Auricom's prototype
(`can_absorb="false"`) throws the weapon away, which still frees the slot;
Qirex's gifted Cannon is fired (9 rounds in a two minute VENOM race on the first
circuit of the list) and its empty `<WeaponSet>` already keeps the craft off
classed weapon pads. Not weighed, and open: nobody aims differently at a craft
that regenerates (Auricom) or takes no slowdown or push, and a score
Eliminator's stale rule, which binds this project's driver only, turns a
long-held gifted Cannon into a Shield as it does any other.

A race without such a craft ticks bit for bit as it did: the state hashes of
2048 and Pulse single races and Eliminators (seeds 1 and 2) match at ticks 2000,
4000 and 6000 (2026-12-22).

Lone AI Feisar prototype, seed 1, 300 s, before and after (lap times in
seconds, wall contact ticks, respawns), 2026-12-22:

| Circuit | Class | Laps before | after | Wall before | after | Respawns before | after |
| --- | --- | --- | --- | --- | --- | --- | --- |
| altima | VENOM | 119.37 | 88.98, 90.50 | 0 | 0 | 0 | 0 |
| altima | RAPIER | 56.45, 58.20, 55.82 | 56.40, 56.87, 56.33 | 10 | 68 | 0 | 0 |
| arena | VENOM | 74.58, 76.22 | 71.43, 77.77 | 0 | 0 | 0 | 0 |
| arena | RAPIER | 49.05, 46.17, 49.57 | 48.75, 48.00, 49.95 | 40 | 71 | 0 | 0 |
| bridge | VENOM | 85.43, 86.10 | 84.68, 86.95 | 5 | 0 | 0 | 0 |
| bridge | RAPIER | 65.65, 66.55, 65.37 | 66.00, 67.08, 66.87 | 189 | 33 | 0 | 0 |
| cathedral | VENOM | 80.17, 84.85 | 79.42, 82.93 | 0 | 1 | 0 | 0 |
| cathedral | RAPIER | 53.30, 56.83, 53.53 | 55.13, 57.35, 54.77 | 33 | 26 | 0 | 0 |
| mall | VENOM | 80.75, 70.00 | 79.18, 64.13 | 0 | 0 | 0 | 0 |
| mall | RAPIER | 43.52, 43.17, 42.27 | 45.60, 42.02, 43.85 | 13 | 0 | 0 | 0 |
| park | VENOM | 76.78, 84.67 | 70.82, 77.78 | 0 | 0 | 0 | 0 |
| park | RAPIER | 47.03, 49.40, 46.62 | 45.87, 48.22, 45.27 | 58 | 68 | 0 | 0 |
| sol | VENOM | 140.12 | 87.47, 72.92 | 3 | 17 | 19 | 6 |
| sol | RAPIER | 45.92, 47.75, 47.95 | 45.18, 44.58, 44.33 | 52 | 34 | 4 | 0 |
| square | VENOM | 61.70, 59.50 | 55.28, 55.07 | 4 | 4 | 0 | 0 |
| square | RAPIER | 42.33, 42.33, 43.67 | 43.48, 41.35, 44.72 | 313 | 2 | 0 | 0 |
| subway | VENOM | 73.67, 92.10 | 77.38, 83.57 | 0 | 0 | 0 | 0 |
| subway | RAPIER | 46.20, 52.27, 48.75 | 47.13, 50.40, 45.83 | 4 | 5 | 0 | 0 |
| tower | VENOM | 104.00 | 90.38 | 0 | 0 | 0 | 0 |
| tower | RAPIER | 57.20, 60.85, 57.98 | 56.07, 59.88, 61.77 | 0 | 22 | 0 | 0 |

`cathedral` at RAPIER is about 1 s a lap slower, with few pads counted there.
Planning alone, without the pad steering, leaves lap times as they were and
moves the wall ticks; pads carry the lap time.

## A craft that turns on its airbrakes

`Piranha2048\4` authors `<Turning amount>` `0.10` against craft `1`'s `0.76`: 45 ticks of full stick turn
it 2.3 degrees, a full airbrake 17.9
([prototype-abilities.md](../ghidra/functions/vita-2048-eu-v104/prototype-abilities.md), "What it is worth on
Piranha's prototype"). `oag_ai::AirbrakeHull` handles such a craft. It uses what a person's craft has: the
two airbrakes as analog inputs, no assist, no extra grip, turn rate or speed.

**Which craft** (read off each title's handling files, 2026-12-22): a craft whose `Turning.amount` is under
`0.03` of its `Airbrake.turn`. Only `Piranha2048\4` qualifies, on 2048 and on Omega, at `0.011`. The next
lowest race craft is `Piranha2048\1` at `0.084`. Read and above `0.1`: the HD-derived teams on 2048 and
Omega with their `_c1` and `_n1` liveries, Omega's own HD-era roster, Pulse (PSP and PS2) and Pure with
their packs mounted (every team each roster lists). HD's roster is above `0.084`, and each title's Zone
handling is `0.14` or more. **The threshold is chosen, not measured**; any value in that gap selects the
same craft. A person's Autopilot pickup flies this craft the same way.

What changes for it, all **chosen, not measured**:

- **Its yaw ceiling counts the airbrake**, the airbrake's yaw at 100 units/s on top of the stick's. The
  corner model, the speed plan's share and the boost gate read that; the steering loop uses the yaw at the
  speed the craft is doing.
- **It holds the airbrake on the side it steers to**, as hard as it steers (the differential is the steering
  command; the gates a stick-turned craft's differential passes are skipped).
- **The rate loop is closed twice as hard.**
- **Past 65 % of its turn it turns rather than brakes**: braking holds the other side on (at
  `Tuning::brake_floor`) and takes away that much of the difference that turns it. The throttle stays off.
- **It is never the field's reference hull**, whose line the stick-turned craft would follow.
- **Running wide, it shifts back.** At full steering lock and more than 30 % of the corridor's room past
  the line on the outside, it spends its sideshift toward the side it steers to, as often as
  `ShipState::shift_lockout` allows. Outside the corridor (100 %) it also lifts the throttle.

Every other craft is untouched: the state hashes of whole races of the other 19 2048 craft (single races at
VENOM and Eliminators at RAPIER, ticks 2000 to 12000), and of one single race on Pulse, Pure, HD and Omega,
are identical before and after (2026-12-22).

**Why the last two rules are needed.** The airbrake's yaw grows with speed (`0.0083 v` rad/s here, plus
`0.09` from the stick), so the tightest steady path is radius `v / (0.09 + 0.0083 v)`: about 80 at 20
units/s, 95 at 40 and 112 at 150. Without the two rules, lone VENOM runs lose their shield in these places
(2026-12-22):

| Circuit, line samples | Entry speed | Plan target there | Tightest radius |
| --- | --- | --- | --- |
| `Sol_2` 1884 to 1994 | 132 | 342 | 94 |
| `Sol_2` 2856 to 71 | 141 | 252 | 48 |
| `Sol_2` 296 to 472 | 131 | 208 | 51 |
| `Sol_2` 1381 to 1443 | 34 | 40 | 71 |
| `Chenghou_Project` 1439 to 1486 | 52 | 67 | 59 |
| `Chenghou_Project` 1998 to 2300 | 127 | none | 115 |
| `cathedral` 1033 to 1100 | 130 | none | 213 |

In the `Sol_2` and `Chenghou_Project` rows the craft runs wide into the outer wall, loses speed, then has
less yaw and grinds along it. Where the plan does slow it (targets 40 and 67) it still hits. The `cathedral`
episode is something else: the speed drops to zero on a stretch the hull can hold, not analysed. A speed cap
made `Sol_2` worse and aiming further ahead was within noise. A person's craft has the sideshift and the lift.

**Board** (`ai_2048_prototype_board`, the prototype in a field of seven, player slot off, 26 circuits,
seeds 0 to 3, 300 s cap, 2026-12-22):

| Craft, VENOM | Mean place of 7 | Wins | Unfinished | Mean ticks to finish |
| --- | --- | --- | --- | --- |
| `4`, seeds 0 and 1 | 2.9 | 27 of 52 | 0 of 52 | 9010 |
| `4`, seeds 2 and 3 | 3.1 | 22 of 52 | 2 of 52 | 8765 |
| `4` without the two rules, seeds 0 and 1 | 3.0 | 30 of 52 | 5 of 52 | 9216 |
| `1`, same slot, seeds 0 and 1 | 5.6 | 1 of 52 | 0 of 52 | 10081 |

The two unfinished runs are `Modesto_Heights` and `arena`, seed 2. FLASH and RAPIER on eight circuits
(Talons Junction, altima, square, sol, subway, mall, park, bridge), 16 runs each: mean place 2.3 and 2.7,
wins 12 and 10, one unfinished at each (`sol` seed 0, `subway` seed 0).

**The sweeps the numbers come from.** The airbrake fold and feedback (VENOM, mean place / wins / unfinished
of 52, without the two rules): plain mixer 4.5 / 16 / 6; feedback at 0.5, 2 and 3: 4.4 / 16 / 5,
4.3 / 17 / 4, 4.1 / 15 / 6; turn-first at 0.65, 0.8 and 0.9 with feedback 1: 3.4 / 28 / 9, 3.5 / 25 / 8,
3.6 / 25 / 10; feedback 2 with turn-first 0.65, 0.8, 0.99: 3.0 / 30 / 5, 3.2 / 26 / 6, 3.3 / 27 / 7. The
shift threshold at 0.0, 0.3 and 0.6 gave lone wall ticks that did not separate. The lift threshold, with
`square` at FLASH over six seeds (wins) and the three failing circuits at VENOM (unfinished of 6): at 0.3,
2 wins and 1 of 6; at 0.6, 4 wins and 0; at 0.8, 5 and 0; at 1.0, 6 and 0; without the lift, 6 wins and
4 of 6 unfinished (both `Chenghou_Project` and `Sol_2` seeds). A difference of one or two unfinished runs is noise: a race that changes anywhere
changes everywhere after.

**Chatter** (lone runs, `square` and `altima`, 2026-12-22, before the two rules): the airbrake difference
changes side about once a second (`0.99` to `1.21`), against `0.03` to `0.12` for craft `1`, which steers on
its stick. The hull's lean changes side as often as craft `1`'s (`0.4` a second), and brake on/off toggles
are comparable (`1.3` to `1.6` against `0.5` to `1.7`).

**Omega: ported.** The same file and driver. Lone runs (VENOM): `square` 58.3, 51.9 and 52.6 s laps with 123
shield left, `altima` 68.0, 60.9 and 63.1 s with 133. Its draw stays off.

## What we build instead

Everything below is **ours**. It borrows the original's structure - authored
line, authored corridor, per-class controller - and replaces the speed schedule,
because the speed schedule is the part that makes the opponents furniture.

### The principle

**An AI craft's ceiling is the same physics the player has.** It gets faster by
driving better, never by being handed thrust. That single rule is what makes
"harder" mean something, and what makes a fair race possible at all.

### The shape

1. **Offline, per track**: from the authored racing line and `oag_physics`,
   derive a speed profile - the speed a craft can actually hold through each
   control point, with lookahead braking so it slows *before* the corner rather
   than in it. A solve, not a tuning table, and deterministic, so it can be baked
   or computed at load.
2. **Online, per tick**: the lateral controller above tracks the line; a
   longitudinal controller tracks the profile. Local avoidance handles traffic
   and incoming fire.
3. **Skill is degradation of a competent driver**, expressed as a vector rather
   than a throttle number:
   - braking margin - how early or late relative to the optimum
   - fraction of the available grip budget used through a corner
   - lateral noise on the line, and how much of the corridor it uses
   - reaction latency to weapons and traffic - built, see
     [Reaction latency](#reaction-latency-a-driver-takes-time-to-notice).
     **Pads are not in it**: the one pad reaction, an Eliminator opponent with an
     empty slot steering for a weapon pad, passes through with no latency, as a
     laid charge does
   - explicit mistake injection, with a recovery behaviour rather than a
     teleport back to the line
   - weapon competence: selection, timing, and how well it aims

   Every one of these is something a human does badly and then does better,
   which is what makes the ceiling legible to a player.

### A pack band for an embedder (2026-12-09)

**No race this game starts has a rubber band on this project's driver**
(2026-12-09). An embedder may opt in, for a race of AI craft that
nobody flies, where the field spreads round the lap and the weapons have nothing
to hit:

```rust
let mut tuning = race.core.sim.ai_tuning();
tuning.pack_band = Some(oag_ai::PackBand { range: 600.0, ease: 0.1, catch_up: 1.0 });
race.core.sim.set_ai_tuning(tuning);
```

`oag_ai::Tuning::pack_band` is `None` by default, so every existing race,
campaign, Racebox, online race and replay drives exactly as before. The law is
**chosen, not measured**. The
behind side (catch-up) was allowed for this opt-in on 2026-12-09.

- **The reference is the field's middle, never a player.** Each tick, before
  any craft moves, `RaceSim::pack_leads` (public, for an embedder that measures
  its own pack) measures every racing craft on the ring by arc length along the
  racing line at its own driver index. The lap standing is not used: it stops at
  a craft's finish, and a background race runs past its laps.
  `oag_ai::pack_middle` cuts the ring at its widest empty arc and takes the mean
  from there. That matches the circular mean for a bunched field and needs no
  trigonometry (`docs/architecture/determinism.md`). A wreck, a craft waiting to
  respawn and a craft on a fork's other route are left out.
- **Both sides act on the driver's own throttle command.** A craft `d` units
  from the middle multiplies its throttle by `1 - ease * min(d / range, 1)`
  ahead or `1 + catch_up * min(d / range, 1)` behind. Velocity is never scaled.
  - It acts on the throttle rather than the speed target, because on a straight
    the target is unbounded: a share of it eases nothing, and the speed a
    catch-up needs is past what full throttle reaches.
  - **The catch-up is a throttle above full**, up to `1 + catch_up`, which
    `oag_physics::controls::update` takes unclamped. This is the same way the
    original driver's own band gets its speed: its thrust law hands the craft
    more than `100` (HD measured `104.58`, `docs/ghidra/functions/ps3-hdfury-eu/ai-controls.md`).
    A `catch_up` of 1.0 goes much further: up to twice full throttle.
  - A throttle the driver has closed (braking for a corner) stays closed.
  - Neither side acts on a jump's run-up, into a dive, or while airborne: the
    speed a gap needs is the plan's. A person-flown slot is never driven by it.
  - With `catch_up` at zero a craft behind drives bit for bit as with the band
    off. The band keeps no state, so a respawned craft carries nothing over.

**Measured on an embedder's race:** six AI craft, nobody flying, a generated
circuit outside this repository. The setup:

- gap: the mean distance from the pack's circular middle, sampled once a second
  over minutes 1 to 3;
- hits: the cues `CannonHitShip`, `RocketHitShip`,
  `MissileHitShip`, `PlasmaHitShip` and `MineExplosion`, over all three minutes.

| Field | Gap, seeds 1-6 | Hits/seed, 1-6 | Gap, seeds 1-24 | Hits/seed, 1-24 |
| --- | --- | --- | --- | --- |
| off | 152.2 | 74.5 | 155.6 | 78.8 |
| embedder's stopgap, velocity x `1 - 0.002 * lean`, both ways, range 600 | 66.2 | 106.5 | 78.5 | 97.7 |
| embedder's stopgap clamped to slow the front only, 0.002 | | | 112.8 | 85.4 |
| `PackBand` front only (300, 0.2, 0) | 65.6 | 84.3 | 64.9 | 78.6 |
| `PackBand` (300, 0.2, 0.2) | 53.7 | 88.7 | 55.5 | 83.9 |
| `PackBand` (300, 0.2, 0.6) | 41.2 | 94.5 | 44.6 | 80.6 |
| **`PackBand` (600, 0.1, 1.0)** | **53.3** | **94.0** | **63.8** | **94.9** |
| `PackBand` (600, 0.1, 1.5) | | | 54.4 | 74.2 |
| `PackBand` (600, 0.05, 1.0) | | | 69.3 | 80.0 |

Reading the table:

- Hits per seed range from 9 to 144, so a six-seed sum is mostly noise. Over 24
  seeds (600, 0.1, 1.0) holds a tighter pack than the stopgap (63.8 against 78.5) with
  hits inside the noise of it (94.9 against 97.7). The six-seed hit total stays
  under the stopgap's (94.0 against 106.5).
- **Front only does not raise hits.** The control shows why: the stopgap's extra
  hits come from the craft behind catching up.
- Past a point a stronger catch-up packs tighter and loses hits again
  (600/0.1/1.5).
- Cannon rounds are about 85 % of hits.

`PackBand` is not `eliminator_pack_scale` (`crates/raceplay/src/eliminator.rs`):
that one is an in-game Eliminator rule, where a leader with nobody ahead waits
for its nearest follower. It is left as it is.

**The original driver's band in a race nobody flies.** Wherever the original
driver flies (the campaign, and every race with opponents unless `--ai ours`;
see "Which AI flies"), `PosBalancing` and `RubberBanding` already apply, read
against the player. That is unchanged. With nobody flying (the attract demo, an
embedder's background race), `RaceSim::rubber_band_reference` used to read
`World::primary_slot`, an AI craft in slot 0. It now reads the racing craft
nearest the field's middle, taken once at the head of the tick, as
`AiManager_SnapshotRacers` refreshes its single player record once a tick.
This is **chosen, not measured**, with no `Tuning`
switch, since no player exists to read. The original's tables come off the
disc, so an embedder with no disc cannot fly the original driver;
`use_original_ai` returns `false` there.

Tests:

- `oag_ai`'s `pack_band_tests`: ahead eases the throttle only; behind with no
  catch-up is bit-identical to band off; behind with catch-up opens the throttle
  past full.
- `oag_raceplay`'s `tests::pack_band`: six AI on the oval fixture, mean gap
  157.6 off against 26.6 with (600, 0.1, 1.0), seed 3.
- `pack_reference_ground_truth::the_original_rubber_band_reads_the_pack_only_when_nobody_flies`:
  Pulse, slot 0 with a person, slots 4 and 5 with nobody.

### Rubberbanding, and the config

Default **off**, and the switch gates **both** player-coupled blocks - the gap
term and the player-position term. Gating only the one named `RubberBanding`
reproduces the original's most-complained-about behaviour under a flag that
claims to have turned it off. That is the practical payoff of the recovery
above, and the reason this page exists before the crate does.

```toml
[ai]
difficulty = "auto"          # or 0.0 .. 1.0
rubberbanding = false        # may the AI read the player's gap or position at all
adaptive = "between_races"   # "off" | "within_races" | "between_races" | "both"
mistakes = true
```

`rubberbanding` and `adaptive` are different axes, and both are needed:

- `rubberbanding` answers **what the AI may read**. False means the player's gap
  and the player's race position are not inputs to anything, ever.
- `adaptive` answers **when a skill change may land**. Its input is always the
  player's *absolute pace* - lap and sector times against the track's own
  optimum from step 1 - never the gap. A player who sets a fast lap gets faster
  opponents whether they are first or last, and that is exactly the property
  that distinguishes this from rubberbanding.

Five rules keep `within_races` honest. They are constraints on the
implementation, not preferences:

1. **Adapt on lap boundaries only.** Continuous adjustment is indistinguishable
   from elastic to the player, whatever it reads.
2. **Freeze on the final lap**, so the adaptation cannot decide the finish.
3. **Apply it to the whole field equally.** Adjusting only the craft near the
   player is gap coupling wearing a different name.
4. **Clamp the per-lap step** - on the order of 0.1 on the skill vector - so the
   pack does not visibly transform mid-race.
5. **Derive it from simulation state only** - lap times out of `oag-race`, never
   the wall clock - so a replay reproduces the same adaptation and
   [determinism](../architecture/determinism.md) holds.

Default `between_races` rather than `both`: within-race adaptation is defensible
but it still costs the player the sense of having earned a gap, so it is opt-in.

**Learning opponents are out of scope.** Systems in the GT Sophy and Drivatar
family exist and work, and both need a training pipeline and a policy budget
that make no sense next to a 60 Hz deterministic simulation whose whole point is
being comparable tick-for-tick against a 2007 handheld game. The skill vector
above is where the effort goes.

One thing worth taking from Pure rather than Pulse: **the fatigue rule**. It is
not player-coupled the way `PosBalancing` is - it caps how long any one craft
may hold station in a window, whoever is in it - and it addresses a real problem
that a field of optimal drivers has, which is that identical drivers stop
producing overtakes. It is on the table as an implementation of the mistake
injection line above, not as a port of Pure's numbers.

## What is built

`oag-ai` is two types and one function. It depends on `oag-core` and
`oag-physics` and nothing else - no asset types, so the controller is tested
against a synthetic circle with no disc image anywhere.

| Piece | What it is |
| --- | --- |
| `Line` | The line to drive, as world-space points, closed, and the **corridor** around it. Built by the caller; on a real track the line is `pos - HOVER_LIFT * down + racing_line * lateral` per spline sample and the corridor is `ai_bound_left`/`ai_bound_right` rebased onto it, so both are **the disc's own**, and it is index-parallel to the sample table so a craft locates itself once per tick rather than twice. |
| `Frame` | One point's worth of corridor: the lateral axis, and how far left and right of the line a craft may go. |
| `Tuning` | The controller's constants, shared by the whole field. **Ours** - none of the disc's own per-class values appear in the tree, per [ADR-0006](../architecture/adr/0006-no-copyrighted-content.md). |
| `Personality` | What makes one driver drive unlike the next: departures from that shared tuning, derived from a seed. See [the field is not one driver eight times](#the-field-is-not-one-driver-eight-times). |
| `Driver` | Three `u32`s: where the craft last found itself, its seed, and how many ticks it has driven. `Copy` and `Eq`, and it lives on `Ship` inside the world snapshot, so a replay reproduces the drive. |

### The plant decides the controller's shape

`oag_physics::engine::steering` feeds the **torque** accumulator, so the steering
input commands yaw *acceleration* - not a rate, and not a heading. On top of that
`controls::ramp_steering` moves the steering state toward its target at a finite
rate, so the input lags.

A controller that sets steering in proportion to how far off the line it is is
therefore proportional feedback around a double integrator with a lag. It
overshoots, corrects, overshoots the other way, and keeps doing it. **The first
version of this crate did exactly that and drove wall to wall.** No gain fixes
it; the loop has to be closed one derivative in.

So the law, per tick: locate the craft in a window around its last index; aim a
speed-scaled lookahead down the line; convert the aim point's offset into the
**curvature** of the arc that reaches it (`k = 2e/L²`, with `L` the *measured*
distance to the aim point, not the requested lookahead); multiply by speed to get
a **target turn rate**; and close the loop on the difference between that and the
turn rate the craft actually has, about its **own** up axis - world up is wrong
the moment the track rolls.

Proportional feedback on a rate is derivative feedback on a heading, which is the
damping the plant needs. Three things fell out of the same fix:

- **No separate cross-track term.** The aim point is on the line and the craft is
  not, so the vector between them already carries the offset. The first version
  added a second cross-track term on top, double-counting the same error.
- **The aim point is interpolated onto its segment**, not snapped to the nearest
  sample. A real track's samples are ~2.5 units apart, and a snapped aim point
  steps by that much each time the walk crosses one - a step in the commanded
  turn rate, injected into a high-gain loop.
- **The airbrakes are symmetric until the steering loop runs out of lock.** A
  single airbrake yaws the craft toward the side it is held, so tying one to the
  steering *command* closes a second feedback loop around a plant that already
  oscillates. What the driver does instead is in
  [the airbrakes](#airbrakes-and-what-a-differential-one-actually-does) below.
  The recovered `<Controller>` has no airbrake term at all, which is consistent
  with cornering on steering and a conservative speed target - and is **not**
  evidence for it.

The speed target is the **smaller of two limits**, taken over the **sharpest**
bend within a braking window rather than at one point ahead - a corner has to be
seen before it is entered.

1. `sqrt(lateral_accel / curvature)`, the ordinary cornering limit: how fast the
   craft can go round before it slides.
2. `max_turn_rate / curvature`, the **kinematic** one, added 2026-09-06. A craft
   at speed `v` on a line of curvature `k` has to yaw at `v * k` to stay on it,
   so a hull that cannot rotate faster than `w` cannot hold that line above
   `w / k` whatever grip it has. It binds above
   `k = max_turn_rate^2 / lateral_accel`, about 0.0125 at the current defaults -
   20 per cent of `07_Track`'s samples and 26 per cent of `06_Track`'s.

**The second was missing and it cost a circuit.** `07_Track`'s tightest arc has
curvature 0.047, radius 21, admitting 33 units/s; the grip term alone said 74 and
the craft arrived at 94. It left the line pointing up to 26 degrees wrong with
slip flat at -8.4 degrees and `grounded` at 1.00 on every tick - so not a slide -
and shed **34-35 shield a lap** grinding down the wall outside it, destroyed on
lap 3 while still banking a clean 49.8s lap. `lateral_accel` cannot reach that
corner from either end: dropping it from 260 to 90 moved the loss from 24.08 to
24.11.

### The estimator has a resolution, and it is `Tuning::curvature_span`

Curvature is measured over a chord triple, and every caller used to pass **half
its own lookahead** as the chord - so the span grew with speed, and at 80
units/s the triple covered ~72 units of track. A corner shorter than that is
averaged with the straights either side of it. `07`'s ~50-unit arc read
**0.0155-0.0186** where its local value is 0.047, understating it 2.5-3x and
putting its own peak thirty samples early, so the yaw limit above was being
applied to a curvature the driver could not see.

`Tuning::curvature_span` caps the chord at **11 units**, measured by
`sweep_curvature_span` in `crates/raceplay/tests/ai_span_sweep.rs`; the field's own
docs carry the table and the criterion. Shield retained is the metric rather
than lap time, because the failure is a craft that laps cleanly *while*
grinding down a wall.

Together the two changes take the twelve-circuit board from **562.04 to 705.68**
shield retained (summed end-of-run, lone Ace, 18,000 ticks) for 1.7s of mean
clean lap, with no circuit losing a clean lap and no respawn added. `07` sheds
28-30 a lap instead of 33-35 and reaches lap 4 instead of being destroyed on lap
3. **The corner is still untakeable at the speed the driver picks** - what is
left is the wall response and the sustained-contact charge, neither of which is
the AI's.

**The span was swept twice, and the first sweep picked a number that broke two
tests.** A cap of 10 is the best solo row inside the geometric band and it turns
`lap_times_ground_truth::every_opponent_that_laps_has_a_lap_time` and
`opponent_weapons_ground_truth::a_field_racing_with_real_pads_does_not_mine_itself_to_death`
red - a single craft wedging in traffic, which twelve *lone*-craft circuits
cannot see and which `just` does not run. The sweep now reports a field board
beside the solo one, and the trap is worth stating on its own: **a green `just`
says nothing about the disc-backed suite.**

**The angle that curvature is built from goes through `oag_core::math::acos`,
not `f32::acos`** (2026-08-15). `Line::curvature` called the platform's own from
the day it was written, which `docs/architecture/determinism.md` forbids:
IEEE-754 does not require correct rounding for a transcendental, so two targets
may differ in the last bit, and a bit in a speed target is a bit in the world
hash. Nothing failed for months because **no cross-platform gate had ever run a
driver** - the physics gate drives a scripted input. `oag_ai::probe` and
`crates/ai/tests/determinism.rs` are that gate now, on all three targets in
release and debug, and its scenario asserts its own curvature *spread* so a
circuit that flattened could not pass by testing nothing. The whole disc-backed
`oag-game` suite - every AI ground-truth test on this page among it - was re-run
after the swap, 643 of 643 green, so no bound quoted here moved. The *sweeps*
above (mean speed, time off throttle) were not re-measured: they are manual
runs, not assertions, and a one-ULP angle would not be visible in a figure
reported to three significant digits.

**`lateral_accel` was measured rather than guessed, after it was guessed once.**
It sat at 55 until 2026-08-11, when it was reported from play as "my craft is
faster than the AI, first place within a few seconds". It was, and the reason
was not the top speed: an opponent reached 283 against the player's 169. It was
that the AI spent **45 per cent of a real race off the throttle entirely**,
braking for corners it could hold flat. Swept on `16_Track`, a minute a run,
seven craft:

| `lateral_accel` | mean speed | off throttle | furthest off the line | laps |
| --- | --- | --- | --- | --- |
| 55 | 90 | 45% | 28 | five of seven onto lap 2 |
| 130 | 113 | 16% | 32 | six of seven |
| **180** | **116** | **8%** | 36 | **six of seven** |
| 220 | 99 | 4% | 46 | four of seven |

**The curve turns over**, which is what makes 180 a measurement and not a
preference: past it a craft is not cornering faster, it is sliding wide, and
both the mean speed and the lap count fall while the distance off the line
climbs. Nothing wrecked at any value tried, so the ceiling is where the craft
stops being quick rather than where it crashes.

**And the synthetic harness cannot see any of this.** `oag-ai`'s
`closed_loop.rs` drives an invented hull - `grip_ground` 40 and `accelcap` 60
against the disc's scaled 10 and 17 - which is not commensurate with a real one,
and at 180 that craft slides 81 units off its line. So the fixture carries its
own tuning beside its own hull, and what it measures stays what it was written
to measure: **controller stability, not the speed target**. The speed target is
a real-data question and `the_ai_drives_the_field_along_the_track` is where it
is answered. `the_default_tuning_is_not_this_ones` pins the split.

### The correction converges too slowly across a wide S-bend, and it is `Tuning::look_speed`

`13_Track` lost 88.48 of its 95.00-shield pool across 18,000 ticks to four
recurring wall sites, every lap, on a circuit with no corner its yaw-rate or
grip limits ever bind on - `head_err` stayed 4-20 degrees and `grounded` was
`1.00` throughout, ruling both out the same way they were ruled out on `07`.
Widening the trace 150-200 samples ahead of each site (rather than only
through the contact) showed the same shape at all four: the craft's own
lateral offset from the line swings 25-30 units across a wide S-bend, its own
AI corridor goes negative 23-57 samples *before* wall contact, and the aim
point the driver's own steering was chasing stayed centred and legal
throughout - `racing_line` reads `0.00` at every sampled index in all four
windows, and the craft's actual offset already exceeds the largest offset
`Frame::clamp` would ever let `Driver::drift` request. So this is not a
line-selection fault: it is the *response* that lags, not the target.

**`Tuning::rate_gain` was swept first, on the strength of its own doc comment
naming it the likeliest lever, and a direct probe ruled it out before the
sweep even ran.** Reconstructing `Driver::steering`'s own arithmetic
(`wanted`, `actual`, and the implied `rate_gain * rate_error` before its
`-1..=1` clamp) against the real simulated state through all four widened
windows shows the command is **already at full lock** for roughly half of
every window and for the samples nearest every contact - there is no headroom
left for a larger gain to spend. The sweep confirms it the expensive way:
`rate_gain` at `10.0` and `20.0` both raise `13`'s own end shield, but both
also break the field - `opponent_weapons_ground_truth`'s own floors (mean
0.70, worst 0.45) fail at `10.0` (worst opponent shield `0.00`, a craft
destroyed) and fail harder at `20.0`, which also drops a lapped opponent from
seven of seven to six.

**`Tuning::look_speed` is the lever that was left**, and the mechanism is
geometric rather than a raw gain: pure pursuit's correction is
`curvature = 2 * offset / distance^2`, and `distance` grows with the
lookahead - so a longer lookahead answers the same lateral offset with a
*gentler* request, exactly backwards from what a craft already outside its
corridor needs during a fast transition. Lowered from `0.35` to **`0.30`**,
swept the same way `Tuning::curvature_span` was - a lone Ace, twelve forward
circuits, 18,000 ticks, against the two committed field fixtures so a value
clean on all twelve *lone* circuits cannot hide a craft wedged in traffic.
The full table is in "Tuning sweep tables" below; the summary is
that `13`'s end-of-run shield rises from `6.52` to `39.07`, the twelve-circuit
solo total rises from `705.68` to `863.10`, and the field floors - which fail
outright at `0.22` and `0.20`, two adjacent points further down the same
slope - **improve** over the old default at `0.30` rather than merely holding,
which is why `0.30` was chosen over the lower values that scored higher on
`13` alone.
**Superseded 2026-09-07** for the field columns: after
`oag_physics::pair::overlap`'s correction the field floors no longer separate
`0.22` or `0.20` from `0.30`, so the reason for `0.30` over the lower values is
gone and it stays shipped unmoved. See "Tuning sweep tables".

**`07_Track` is unchanged by this**, at `0.00` end shield in every row swept.
Its per-lap loss falls (28-30 down to 22-25 at `0.30`) but the craft still
ends the run destroyed, exactly as it did before. That is `07`'s own
wall-response question - whether contact damage should charge every tick of a
sustained low-speed graze at all - and it is untouched here: `CONTACT_DAMAGE_SCALE`
is confidence 94, measured live against the running original at `0.035000`
on 25 of 25 calls, and nothing in this section's evidence bears on whether
that scale is right for a *sustained* graze rather than for the discrete
impacts it was measured against. Left open.

### Airbrakes, and what a differential one actually does

Reading the force law before designing against it changed what the feature is.
From `oag_physics::airbrake::evaluate`, with `imbalance = L - R` and the left
side held:

| term | effect |
| --- | --- |
| `local_angular.y = speed * turn * imbalance * 0.001` | nose yaws **toward** the braked side |
| `world += right * speed * amount * imbalance` | body pushed **away** from it |
| `world += forward * speed * slide * 0.001` | **forward**, so it adds a little speed |
| grip `max(L, R) * (0.01 - slidegrip) - 1.0` | lateral grip cut as hard as by both sides |

Three of those four are the wrong sign for what "trail braking" usually means,
and a fifth fact settles it: `ShipState::brake`, which is the only thing that
actually slows the craft, rises only while **both** inputs are positive. So a
differential airbrake is **not a brake**. It is yaw authority bought with grip,
and the driver spends it only where the steering loop has run out of authority
of its own - `Tuning::trail_saturation`, a deadband that keeps it out of the
small-signal regime, a curvature floor and exit-decay check that keep it off
straights and corner exit, and a check against the craft's own weapon-hit and
collision timers. See "The corner-entry gate was wrong" below for what that
replaced and why.

The design deliberately does not lean on the forward term: `params::Airbrake`'s
own doc records that whether `drag` accelerates or decelerates is unresolved, and
a feature justified by yaw authority survives that being settled either way.

**A second finding, which made the symmetric brake proportional.**
`oag_physics::controls::update` gates the brake ramp on a strict boolean over the
raw command and its rate never reads the level, so commanding `0.3` on both sides
and commanding `1.0` decelerate *identically*. What the level changes is
`max(L, R)`, which is what the grip coefficient reads. A proportional brake is
therefore a dial on **how much cornering grip the deceleration is bought with**,
not on how hard it stops - which is a better knob than the one that was being
reached for, and is why a driver only just over its target now keeps the grip it
is about to need. The `> 0.0` gate is faithful for the PSP's digital shoulder
buttons and degenerate for the analog axis the input snapshot admits, so
`Tuning::brake_floor` keeps the driver out of the epsilon-command exploit rather
than the recovered law being "fixed".

**Measured**, over 1,800 ticks on the closed-loop oval, differential against
symmetric:

| corners, with 400-to-700-unit straights | peak error from the line |
| --- | --- |
| 120 units - the craft is not grip-limited | 7.5 against 7.4 |
| **60 units - the craft understeers** | **19.2 against 21.4** |
| 45 units | 55.2 against 56.3 |
| 35 units | 98.5 against 98.8 |
| 25 units | 163.3 against 164.6 |

So it earns its place exactly where the argument says it should, and is within
noise where the craft could already make the corner. That small negative on the
wide oval is recorded rather than tuned away.

**And the gain is not monotonic in how tight the corner is**, which is the part
worth knowing before tightening the fixture to "test it harder". A 98-unit peak
error on a 35-unit corner is a craft missing the turn and rejoining rather than
one cornering badly, and a craft that far outside the corridor has no grip left
for extra yaw to spend. The benefit peaks where the craft is **marginally** past
the steering's authority.

`Race::step_opponents` gives each craft **its own** `Environment`, from the
sample its own driver is standing on. Sharing the player's would fly seven craft
against the player's piece of track, which is what the old "they do not move"
comment in `race.rs` was warning about.

**A wrecked opponent stops driving.** A single race runs with `Damage` on, so an
opponent grinding a wall empties its pool exactly as the player does. It is then
stepped with released controls rather than skipped, because the destroyed
sequence runs inside the step and has to finish. Nothing reads its `Eliminated`
state afterwards, so it coasts, settles and is passed - the explosion, the
respawn and the elimination bookkeeping are all unbuilt.

### The corner-entry gate was wrong, and what replaced it

Reported from play: the AI and the autopilot did not appear to use the
airbrakes at all, and clipped tight corners. Measured headlessly - `VENOM`/Ace,
one craft solo, two laps of Talon's Junction (`oag_pulse::race::DEFAULT_TRACK`,
5,336 ticks), a temporary `eprintln!` inside `Driver::drive` - and confirmed:
`driver::pace::trail`'s gate, `speed < target`, is not an overspeed check on
corner exit only, the way its own reasoning above assumed. `target` is a
*modelled* limit from the corner ahead, and a craft can be saturated on the way
**in** - full lock, large turn-rate error - while still measurably below it.
On the corner that cost the most: `command` pinned at `±1.0`, `rate_error`
0.5-0.6 rad/s, for over ten consecutive ticks while speed collapsed from 111 to
39.5 units/s and `target` sat at 160-180 throughout. `speed < target` held on
every one of those ticks, so the differential was zero on all of them - the one
corner on the lap that needed it most.

**The obvious fix does not survive contact with a real track.** Replacing the
condition with `!target.is_finite()` - off only on a genuine straight, where
`corner_target` returns infinity - passed every test in `tests/closed_loop.rs`,
including the stability guard, because that file's `oval_of` fixture builds its
straights from exactly collinear points and so `target` really is infinite
there. **A real racing line's sampled points are never exactly collinear**:
over the full two-lap Talon's Junction trace, `target` was infinite on **zero**
of 5,336 ticks, against 303 on the closed-loop oval in the same length of run.
So the replacement gated out nothing on disc geometry - it was equivalent to
removing the gate outright - and on the real seven-opponent field
(`opponent_weapons_ground_truth::a_field_racing_with_real_pads_does_not_mine_itself_to_death`,
a real minute of racing with the disc's own pads) that ground one opponent's
shield to zero, against a comfortable `full * 0.45` clear with the gate
unmodified. The attempt was reverted in full.

**What actually separates corner entry from corner exit, measured on the same
lap, is not `speed` or `target` at all - it is curvature's own trend.** Two
real saturated stretches, both holding `speed` a similar fraction below
`target` throughout: one flat-to-rising in curvature (still working the
corner), the other falling steadily (the corner opening up on exit, curvature
0.0274 down to 0.0117 over 63 ticks as the craft pulled away). `speed`/`target`
cannot tell these apart; curvature's trend can. `Driver::peak_curvature` tracks
the high-water mark since the line last went straight, resetting only when
curvature drops to a floor small enough to be chord noise rather than a bend -
0.0003-0.0005 on Talon's Junction's own straights, against 0.0056 and up
everywhere the driver was genuinely saturated on a real one. `0.001` sits in
that gap. `trail` now reads exit as curvature having fallen to `0.7` of that
peak, a threshold chosen well inside the measured decline and well outside the
~5e-5 tick-to-tick noise the chord estimate carries mid-corner.

**A second, unrelated failure surfaced by the same instrumentation, run over
the seven-craft field test with the slowdown and stun timers logged
alongside**: a weapon hit **halves a craft's speed in one tick**
(`ShipState::slowdown_timer` arms the tick after), which the pure-pursuit loop
reads as exactly the shape of a genuine corner - `command` and `rate_error`
both saturate correcting the sudden mismatch between heading and velocity - on
track geometry that is nearly straight throughout (curvature ~0.0026-0.0028 the
whole episode, well under any real corner). `oag_physics::forces::evaluate`
already skips lateral grip entirely while the timer runs, so a differential
spent there buys nothing at all; `trail` now gates on `slowdown_timer` and
`stun_timer` (the latter currently unarmed by anything in this codebase - see
`ShipState::stun_timer`'s own doc - gated anyway, for when it is).

**Consequence for the closed-loop suite**: `tests/closed_loop.rs`'s `oval_of`
straights are exactly collinear and so cannot exercise the curvature floor the
way disc geometry does - the same blind spot that let `!target.is_finite()`
through. `tests/closed_loop_real_geometry.rs` adds a straight built with a
small lateral wobble (0.001 units of curvature, inside the measured
0.0003-0.0005 band) so three consecutive points are never exactly collinear,
and asserts the differential still never fires on it.

Net effect on the disc-backed suites: `opponent_weapons_ground_truth` and
`race_ground_truth`'s solo and field benchmarks were re-run against the change
(`just test-data`); see their own test bodies for the current numbers. The AI
determinism reference (`crates/ai/tests/determinism.rs`) moved on all three
rows, `Solo` included this time - unlike the `social` axis entries above, the
differential is reached by a lone craft on the scenario's own corners, so a
change here was always going to show there. `oag_gameplay`'s own reference
moved too, but only mechanically: neither of its scenarios ever calls
`Driver::drive`, so `Driver::peak_curvature` joining the hash is one more
`u32` a tick and no behaviour, the same shape `roll_decided` and `reflex`
moved it for before.

### The gate was right, the magnitude was not - `--race --autopilot` found it

Reported from play, the same day: with the gate above fixed, `--race
--autopilot` (Pulse PSP EU, VENOM, Elite - the CLI's own defaults) still showed
no visible airbrake through Talon's Junction's own U-turn, and the craft "takes
a normal turn" through the one corner the differential most exists for.
Instrumented the exact code path `--autopilot` runs
(`RaceSim::autopilot_controls`, which shares `ship.driver.drive` with every AI
opponent) rather than the synthetic ovals: the gate **was** opening - 19 ticks
of the corner engaged it - but the differential it computed peaked at **7.67**
of the airbrake's `0..=100` range. Barely there against a symmetric brake
already near its own ceiling.

The cause was arithmetic, not logic: `Tuning::trail_saturation` (`0.85`)
implies a turn-rate-error threshold of `0.85 / rate_gain` = `0.17` rad/s at the
defaults, and `Tuning::trail_deadband` sat at `0.15` - `0.02` rad/s of headroom
between "the gate is allowed to open" and "the magnitude computed from it is
still zero". A driver saturated exactly at the gate's own threshold, which real
corners spend most of their time doing rather than pinned at absolute full
lock, computed almost nothing.

Fitted against the same real corner, `Tuning::trail_saturation` swept alongside
wider `trail_deadband`/`trail_gain` values, cross-checked on the real
seven-opponent field test that caught the original gate's own regression:

| `trail_saturation` | engaged ticks | mean magnitude | field energy (mean-of-means) | depleted craft |
| --- | --- | --- | --- | --- |
| `0.85` (old) | 19 | 4.6 | 0.67 | 0 |
| `0.6` | 58 | 23.9 | 0.58 | 3 |
| **`0.7`** (chosen) | **41** | **25.2** | **0.67** | **1** |

`0.6` engages for the longest stretch of the corner and no stronger a
differential than `0.7` - both `trail_deadband` (lowered to `0.05`) and
`trail_gain` (raised to `3.0`) hold the *magnitude* wherever the gate is open,
regardless of which of the three saturation values is doing the gating. What
`0.6` costs, that `0.7` does not, is real: a full seven-opponent field over a
minute of racing with the disc's own weapon pads spends measurably more grip
fighting more of every corner, and the energy floor
`opponent_weapons_ground_truth` guards reads that as three depleted craft
instead of one and a mean-of-means back down near its own `0.5` floor rather
than matching the pre-retune number. `0.7` is the point on this three-value
sweep that keeps more than double the old engagement and the old field-energy
margin at once. Zero respawns through the U-turn at every point swept,
including `0.6` - the corner was never missed on this run at any of the three,
only how much of the field's own grip it cost.

See `Tuning::trail_saturation`'s own doc for the exact constants, and
`crates/ai/tests/determinism.rs`'s history for why all three rows moved a
second time the same day.

### The field is not one driver eight times

**Reported from play, 2026-08-11: the opponents followed the line so exactly
that they drove in single file.** That is what a field sharing one controller and
one line has to do - there is one best place to be and nothing to separate two
craft that both compute it - and no amount of tuning fixes it, because the
tuning is the thing they share.

So each craft carries a **seed**, and a personality is drawn from it: a set of
departures from the shared `Tuning`. **All of it is ours**; the original varies
its field by scheduling thrust against the player's position, which is the part
[this page refuses to port](#what-we-build-instead).

Since 2026-08-11 the seed is drawn out of a **pilot** rather than out of one
fixed set of ranges - see [pilots](#pilots-and-the-personalities-drawn-inside-them)
below. The axes are the same either way:

| Axis | What it varies | Balanced range |
| --- | --- | --- |
| `line_bias` | which side of the line this craft holds, and how far, as a fraction of the room on that side | 0.25-0.85 either way |
| `wander` | how much of that room it spends drifting about the bias | 0.10-0.30 |
| `wander_rate` | how fast the drift moves | one step per 2.5-7 s |
| `look` | multiplier on the lookahead - how far down the road it aims | 0.85-1.15 |
| `commitment` | multiplier on the grip it assumes through a corner | 0.93-1.05 |
| `patience` | multiplier on how early it starts braking | 0.85-1.20 |
| `trail` | multiplier on how readily it rotates the craft on the airbrakes | 0.7-1.1 |
| `width` | multiplier on how much of the corridor it uses at all | 0.9-1.1 |
| `inside` | bias toward the inside of the corner ahead, **signed by the corner** rather than fixed to a side | 0.0-0.15 |

Two of those do the visible work. **The bias** puts eight craft on eight parts of
the track instead of one line, and **the commitment** gives them eight different
corner speeds, which is what opens a gap and closes it again over a lap - corner
speed goes as the square root of it, so a few per cent of grip is a couple of per
cent of speed. The rest is texture. **The ranges are ours and were picked to
spread the field around a controller that is known to be stable**, not tuned
against anything: the shared `Tuning` stays the centre of the distribution, so
what `closed_loop.rs` measured still describes the middle of the field.

Four properties the implementation has, each for a reason:

- **The room comes off the disc.** `ai_bound_left` and `ai_bound_right` are
  authored per control point, so how wide the field runs is the *track's*
  property and narrows where the artists narrowed it. The bounds are rebased
  onto the racing line when the line is built - the disc stores all three as
  offsets from the sample's own centre, and a driver only ever asks how far it
  may stray from the line it is driving. `Tuning::corridor_use` is **0.6** of
  whichever side is being leant toward, so the corridor's own edge stays a
  backstop rather than a target.
- **The drift moves the aim point, not the steering command.** Noise on the
  command is noise inside a rate loop with a gain of five and nothing filtering
  it. Noise on the point being aimed at is a driver choosing a slightly
  different line, and the controller underneath is unchanged.
- **The corridor is interpolated onto the same segment fraction the aim point
  is.** A bound snapped to the nearest sample steps by ~2.5 units every time the
  walk crosses one - the same trap the aim point itself was already interpolated
  to avoid, one level further out.
- **No `sin`.** The drift is integer-hashed value noise with a smoothstep
  between whole steps (`crates/ai/src/noise.rs`). IEEE-754 does not require
  correct rounding for transcendentals, so a sine resolves to the platform's
  libm and the simulation stops being bit-identical across the three operating
  systems CI runs. See [determinism](../architecture/determinism.md).

**Nothing here reads a clock, the world's generator, or another craft.** The
personality is a pure function of the seed, the drift is a pure function of the
seed and the driver's own tick count, and the seed is a pure function of the
race's seed and the craft's slot - so the same race fields the same eight
characters on every replay, and drawing a personality from `World::rng` (which
would move every later pickup roll) was deliberately not done.

**Until 2026-08-11 the field had no idea another craft existed.** What it has
now is [a view of its rivals](#what-a-driver-can-see-of-the-grid), plus
blocking, yielding, a lift off a craft ahead, mine avoidance, and - since
2026-08-24 - a deliberate shove: see
[being provoked, and shoving](#being-provoked-and-shoving). **Corrected
2026-09-07**: this paragraph read "anything that touches another craft on
purpose" as still missing well after `Driver::ram` landed; it does not touch
`Driver::social`'s own paragraph below, which was already accurate. What
still is not built is a distinct overtaking *line* - a driver does not choose
a different path to pass, only a lean off the one it already drives - and a
ram may only ever target the player, never another AI craft (`ram.rs`'s
`PLAYER_SLOT`, a deliberate gate against an AI-on-AI pile-up, not an
oversight).

### Pilots, and the personalities drawn inside them

A personality is what one craft got. A **pilot** is the distribution it came out
of - so four aggressive craft are four different aggressive drivers rather than
one aggressive driver four times, which is the argument that put a personality on
each craft in the first place, applied one level up. Four ship, all invented:

| Pilot | Drives like |
| --- | --- |
| `balanced` | the field as it drove before pilots existed - the same spans, exactly |
| `aggressive` | brakes latest, commits hardest, least wander, tightest inside line, rotates on the airbrakes |
| `passive` | looks furthest ahead, brakes earliest, gives up corner speed for a tidy line |
| `shy` | runs widest and slowest, and will yield once it can see who is behind it |

Which pilot a slot draws comes from the race seed through **a stream of its
own**, deliberately not the one `Driver::for_slot` uses: sharing it would tie a
craft's pilot to its personality seed, so the aggressive slot would always be the
one that also drew a high commitment and a field of eight would be four
characters wearing eight names.

**The draw order is frozen, and this is the rule to read before touching
`Pilot`.** Draws one to seven are the ones that shipped before pilots existed, in
that order, for ever; a new axis appends after them and never goes between. Two
things rest on it. `Pilot::BALANCED` holds the spans the old code used, so
`Personality::from_pilot(&BALANCED, seed)` reproduces the pre-pilot personality
**bit for bit for every seed** - which is what made introducing pilots a change
to no behaviour and no world hash, and it is pinned by a table of `f32::to_bits`
literals captured before the refactor rather than regenerated after it. And every
pilot consumes the *same* draws in the same order, so an axis a pilot holds fixed
still spends its draw (`Span::fixed`, `Lean`) - skipping it would silently
re-roll every later axis, and only for that pilot.

Draws **17, 18 and 19** are the three roll axes below, appended 2026-09-06 in
that order and fixed there.
`every_built_in_pilot_still_draws_what_it_drew_before_the_roll_axes_were_appended`
(`crates/ai/src/pilot/tests.rs`) is the guard, and it covers all four built-ins
across all fifteen earlier axes rather than one pilot across seven - because
draws eight to sixteen had nothing pinning them, and those are exactly the ones
a mid-order insert would move.

### The original's opponents never roll (2026-12-12)

An opponent flown by the original driver (`RaceSim::use_original_ai`) arms no
roll. Our `advance_gesture` reads the craft's own stick as the second tap
source, and the original driver's stick swings across +-0.7 in the air, so
before this it completed right-left-right and paid `roll_cost`. Measured on
Chenghou with Pure's craft (PHANTOM Elite, weaponless, 8 seeds x 7 craft): a
mean drop of 59.2 per craft was walls 3.4, craft contact 4.2, **rolls 51.6**;
afterwards the drop is 6.9 and rolls 0.0. Pulse craft there lost 1.7 to rolls.
The environment's `barrel_rolls` is off for those slots (`field.rs`,
`original_driven`); our own driver's slots keep `roll_request` and the gesture.

Per title, the original opponent cannot roll: Pulse and Pure (the roll reads
only the human's pad block, `input-bindings.md`, confidence 85; Pure inherits
it, its roll code is the same engine); HD, 2048 and Omega are not read for
this and inherit by lineage (Pulse to HD, HD to 2048 and Omega). No title
differs, so there is no `Title` field. Board effect: Pulse 01_Track (8 seeds)
walls fall (5, 1, 14, 10, 19, 28, 0, 6 to 1, 1, 3, 2, 3, 12, 0, 2 ticks);
Pulse 05_Track, 2048 cathedral and Omega park are bit-identical (no roll was
armed there).

Omega's reversed Amphiseum has a 140-unit drop. An opponent that fires its
Turbo at the lip (the original's Turbo has no track gate) reaches 358 u/s in the
fall and lands in a reset volume near (-517, 24, 227), line index 541-805, with
or without rolls (same tick, same craft). The Omega gate had excused that
respawn only because a roll's shield cost looked like a weapon hit; it now names
a running Turbo as a cause too (`omega_original_ai_ground_truth`).

### Our AI barrel-rolls on purpose, and the original's never did

**A deliberate, authorized deviation, not a fidelity gap.** The original reads
the barrel roll's tap history out of the human player's pad block and nothing
else - recovered at confidence 85, three independent legs, on
[input-bindings.md](../ghidra/functions/psp-pulse-usa/input-bindings.md). Its
opponents therefore never roll. Ours do, on a directive of
2026-09-06: an `Ace` rolls whenever the energy budget allows, and lower tiers
roll less.

Four gates, outermost first. The first two are recovered and the deviation sits
**on top of** them rather than through them:

| # | Gate | Where | Provenance |
| --- | --- | --- | --- |
| 1 | airborne | `oag_physics::barrel_roll::advance_gesture` | recovered, 88 |
| 2 | `cost < shield` | `oag_physics::barrel_roll::arm` | recovered, 90 |
| 3 | the energy budget | `ShipControls::roll_shield_floor` | **invented** |
| 4 | difficulty propensity | `Difficulty::roll_appetite`/`roll_caution` | **invented** |

Three pilot axes carry it, so a player retunes them in a file rather than in a
rebuild:

| Axis | What it does |
| --- | --- |
| `roll_chance` | whether it commits, **once per airborne window** - a probability, not a rate |
| `roll_floor` | the fraction of the shield pool it will not spend below |
| `roll_airtime` | how many **seconds** a flight has to have lasted first |

Two decisions worth stating, because each is the sort a later reader would
otherwise assume was an oversight:

- **Provocation does not feed it.** The grudge scales what a driver does to
  *other craft*, never what it asks of its own, and a roll is entirely the
  latter - it spends the driver's own shield for the driver's own turbo, aimed
  at nobody. Wiring it would make an angry AI *faster*, which is the failure
  `provocation`'s own cap exists to prevent, and it would close exactly the
  rubber-banding loop [this project refuses to port](#what-we-build-instead):
  overtake an AI, it gets provoked, it rolls, it boosts, it repasses you.
- **The driver asks for the roll directly** rather than synthesising the
  three-tap gesture on its own steering axis. `ShipControls::roll_request` is
  the request, on the same pattern `ShipControls::sideshift` already sets: a
  caller that has decided sets it, and a real pad leaves it empty and arms
  through the gesture. Routing an invented intent back through the recovered
  input path would make the two indistinguishable in a year's time.

`Difficulty` degrades it the way it degrades everything else - `Ace` is the
pilot's value untouched, and `Elite`, `Skilled` and `Novice` take a lower
chance, a *raised* floor and a *longer* minimum airborne time.

#### What it costs on the disc, measured

One craft alone, 18,000 ticks, every forward circuit, each cell **arms /
shield spent** out of a 95-unit pool. `crates/raceplay/tests/ai_roll_ground_truth.rs`,
`OAG_SWEEP=1`. **Re-measured 2026-09-07**, after `Tuning::curvature_span` and
`Tuning::look_speed` moved (see the S-bend section above) - the original
2026-09-06 table is superseded, not merely stale, since both knobs change how
long a craft spends airborne and therefore how often it clears
`roll_airtime` at all:

| Pilot | Novice | Skilled | Elite | Ace |
| --- | --- | --- | --- | --- |
| `aggressive` | 4 / 30.4 | 12 / 91.2 | 18 / 136.8 | 40 / 304.0 |
| `balanced` | 1 / 7.6 | 7 / 53.2 | 6 / 45.6 | 22 / 167.2 |
| `passive` | 0 / 0.0 | 1 / 7.6 | 0 / 0.0 | 5 / 38.0 |
| `shy` | 0 / 0.0 | 0 / 0.0 | 2 / 15.2 | 1 / 7.6 |

Summed over all four pilots, the specified ordering holds
cleanly: **5 -> 20 -> 26 -> 68** rolls, novice to ace, monotonic. **Per pilot it
does not always hold**, and the counts explain why rather than a design fault:
`balanced` (7 skilled vs 6 elite), `passive` (1 skilled vs 0 elite) and `shy`
(2 elite vs 1 ace) each show a one-roll inversion in the middle tiers. Every
inversion sits on totals in the low single digits - a once-per-flight coin
toss over twelve circuits is a small sample, and each tier draws its own
`Personality` scalar from the same `Pilot` span per race, so a different
circuit-tier pairing draws a different point in the range even though the
range itself is fixed. `aggressive`, the only character with double-digit
counts at every tier, is monotonic at every step - which is the tell that this
is sampling noise on a rare event and not the propensity axes failing to
degrade.

The lowest any craft finishes on, on a circuit it laps cleanly, stays close to
where it was: **09_Track remains the worst case**, though `aggressive` at Ace
is now less extreme (34.2 left against the old 21.7, `Tuning::look_speed`
having changed the driving under it). `05_Track` and `07_Track` finish on
nothing at every tier *including the ones that armed no rolls at all*, so that
is the circuits' own doing rather than this mechanic's - unchanged from
before. **A separate, pre-existing pathology surfaced in this re-run and is
not this mechanic's either**: `13_Track` at `novice` respawns a lone craft
**221 to 349 times** for every one of the four pilots, finishing the run on
lap 1-3 rather than 4, all with zero rolls armed - a Novice-tuned craft simply
cannot get through `13_Track`'s authored jump at `grip_believed` 0.30. That is
`Difficulty::grip_believed`'s territory, not the roll axes', and is flagged
here rather than chased, since chasing it is outside this pass's scope.
Chased in [a follow-up below](#the-13_track-novice-pathology-chased).

**Two things the original measurement changed, and they still hold.** The
invented `0.20` shield floor that `oag_physics` carried as a bare constant is
still a number no built-in uses, and `shy` still rolls a handful of times
across the disc rather than never, because never is the original's behaviour
and not this one's.

The harness forces the pilot rather than letting the grid draw it, and that is
not a detail: `pilot_for_slot` hands slot 1 the same character on every circuit,
so an unforced lone-craft benchmark measures one of the four and reads as the
field's. **This is also why a lone-craft table alone cannot answer whether the
mechanic fires in a real race** - see the full-grid measurement below.

#### Does it fire on a full grid, not just in isolation?

Everything above isolates one craft. `crates/raceplay/tests/ai_roll_ground_truth.rs`'s
`every_tier_of_a_full_grid_arms_no_fewer_rolls_than_the_one_below_*` per-seed tests and
`an_ace_pilot_rolls_more_than_a_novice_pilot_in_the_same_race` run `09_Track` -
the worst-case circuit above - with nothing switched off: seven opponents,
each drawing its own pilot, weapons and traffic live.

**The airborne gate is the bottleneck, not the propensity axes.** Across all
28 craft-tier combinations measured (seven opponents at each of four
difficulty tiers), every jump on `09_Track` lands in a narrow band -
**0.47 to 0.62 seconds**, one outlier at 5.07s from a respawn-relaunch rather
than a driven jump. `Difficulty::roll_caution` raises `roll_airtime` for
anything below Ace by 1.3x (Elite) to 2.4x (Novice), so a `BALANCED` pilot's
raw 0.45-0.70s threshold becomes 0.59-0.91s at Elite and 1.08-1.68s at
Novice - **above every ordinary jump this circuit produces**. Novice, Skilled
and Elite armed **zero** rolls between them, all 21 craft, across the whole
run; only Ace - whose threshold is the pilot's own, untouched - reached one
craft that armed 4. That is the propensity axes working exactly as specified
(a lower tier needs a longer jump before it will even consider rolling) run
into a circuit that mostly does not offer one: on `09_Track` specifically,
only Ace is structurally reachable at all for most pilots, which is a fact
about this circuit's jumps rather than a bug in the tempering.

**"Ace against the lower tiers" cannot be built as a physically mixed grid** -
`race::Options::difficulty` is race-wide, so `Race::start` derives one shared
`Tuning` (grip, turn allowance, mistakes, reaction) for the whole field; there
is no per-slot difficulty to ask for. The honest substitute
`an_ace_pilot_rolls_more_than_a_novice_pilot_in_the_same_race` runs instead:
`Tuning` fixed at Ace for everybody (so nobody is slow because it cannot
corner), each opponent's *pilot* separately tempered to a named tier
(`BALANCED`, two of each tier). On `09_Track` this measured **zero arms at
every tier**, Ace included - consistent with the uniform-grid finding above,
since `BALANCED`'s own raw airtime (0.45-0.70s) already sits at the edge of
what this circuit's ~0.5-0.6s jumps clear, and 0 vs 0 says nothing about
ordering either way. **This is the airborne-window finding again, not a new
one**: on a circuit whose jumps run short, `BALANCED` and every tier below Ace
compete for a threshold the circuit rarely clears, and small per-race sample
counts (12-14 jumps a race) make an all-zero outcome unremarkable rather than
alarming.

Shield economics on the full grid, `09_Track`, uniform tiers, end-of-run
(**not per-lap** - see the per-lap figures in the section above, a different
unit): 21 of 28 craft finish with more than half their 95-unit pool; the worst
single craft (`elite`, one opponent) is destroyed outright (`0.0`, lap 3 of
4), which is wall contact and lap-time pressure rather than the roll mechanic
- it never armed one. No craft anywhere in the full-grid runs rolled itself
below the 10-shield floor `no_tier_rolls_itself_down_to_nothing` guards.

#### The website race's roll payouts: 13 against 7 was dice (2026-12-08, confidence 80)

Claim from the site-handling lane: on the website's background race (six craft, generated
figure-eight, no disc, `track_race` with `Controller::Watched` slot 0), paid rolls in slots 1 and 2
over seeds 1-10 were 13 on the base handling and 7 on the fitted one. Settled by counting, per
flight, `wants_to_roll` arms (`roll_armed` rising edge in the air) against payouts
(`roll_payout_timer` rising edge), on engine `d58dad375` (the website's pin `aaf09a8e5`), 7200
ticks a seed. The base handling is the pre-fit `track_race::ship()` (grip_ground 2, steering
falloff 200 and gain 400, airbrake turn 3, slidegrip 0.005, drag 5, accelcap 40). The sweep is a
scratch test in the website's `game/tests` (the track generator is not in this repository): per
seed it ticks `race::start` with the ship swapped and records every flight's take-off speed,
longest airtime, arms and payouts.

| Seeds 1-10 | Flights | Arms | Paid | Landed unfinished | Slots 1+2: flights / arms / paid | Seeds with no paid roll in slots 1+2 |
| --- | --- | --- | --- | --- | --- | --- |
| Base | 185 | 29 | 28 | 1 | 62 / 10 / 9 | 4 |
| Fitted | 180 | 31 | 31 | 0 | 60 / 6 / 6 | 5 |

| Seeds 1-180 | Flights | Arms | Paid | Unfinished | Arm rate per flight | Slots 1+2 arms |
| --- | --- | --- | --- | --- | --- | --- |
| Base | 3264 | 750 | 745 | 5 | 23.0 % | 195 |
| Fitted | 3269 | 664 | 660 | 4 | 20.3 % | 175 |
| Control (fitted, `grip_ground` 10.9) | 3297 | 692 | 688 | 4 | 21.0 % | 183 |

- **The 13 to 7 gap is not there on today's main**: 9 to 6 paid in slots 1 and 2 (10 to 6 armed),
  and over the whole field the fitted handling arms *more* (31 against 29) on these seeds.
- **Every flight reaches the decision.** Seeds 1-60: all but 6 of 1089 base flights and 1 of 1083
  fitted flights outlast `roll_airtime` (0.40-0.70 s); the median flight is 1.60 s on both
  handlings and the longest 1.70 s (fitted) and 2.02 s (base). Flights per seed match (18 against
  18). So the airtime term is not the cause: both handlings put every flight past the gate.
- **What differs is the coin.** `wants_to_roll` draws `roll(seed, phase, ROLL_STREAM)` once per
  flight, `phase` being the driver's tick count, so a handling that moves a take-off by one tick
  draws a different number. The arm rate is the pilots' mean `roll_chance` (about 0.21). The control
  nudges grip by 1 % and moves the total by 28 arms (fitted 664, control 692); base against fitted
  is 86 arms in 3264 flights, 2.6 sigma of a binomial and 1.7 sigma off the control. Read as
  dice, with a possible small residual (about 2 points of rate) that 180 seeds cannot separate; no
  term in `wants_to_roll` reads the handling.
- **Unfinished rolls are rare and invisible to `loop_hold`**: 5 of 750 base arms and 4 of 664
  fitted, about 0.15 % of flights. Each was a late arm (0.53-1.52 s into the air) on a flight that
  landed within 0.1-0.7 s of it (a roll needs 0.33 s past `COMPLETION_SPLIT`), at take-off speeds
  of 2-252 u/s, so not a fast-jump effect. Nothing to tune.

No `oag-ai` term moved. A website test that needs "the field rolls at least once" should pick its
seed by that count, not by the handling.

### Airtime per circuit (2026-09-07)

How much airtime a lone craft gets on each circuit-direction bounds where a roll can fit at all.
One craft alone, 18,000 ticks, the `BALANCED` pilot tempered per tier, VENOM unless noted, all 24
circuit-directions; windows broken by a respawn are filtered out (both cutoffs chosen, not
measured). `crates/raceplay/tests/airtime_budget_ground_truth.rs` regenerates the table
(`OAG_SWEEP`). The easiest threshold on the disc is Ace with the least demanding pilot, 24 ticks
(0.40 s); Novice's floor is 58 ticks.

| Circuit | Longest airborne window | Reading |
| --- | --- | --- |
| `03_Track` Moa Therma and its reverse `19_Track` | 11 ticks (0.18 s), VENOM and `03_Track` PHANTOM | no roll at any tier (`19_Track` not run at PHANTOM) |
| `13_Track` and its reverse `29_Track` | 18-21 ticks where measurable | no roll; `13_Track` Novice and `29_Track` Novice cannot get round the jump at `grip_believed` 0.30 |
| `09_Track` | 0.47-0.60 s | locks out Novice, Skilled and Elite |
| `25_Track` (`09_Track` reversed) | 103-104 ticks, no respawn | clears every tier |
| `17_Track` (`01_Track` reversed) | 174-176 ticks | not counted: both rows respawn-touched, Novice and Elite unmeasurable |
| `05_Track` Novice | 73 ticks | short, respawn-touched run; wants a clean re-run |

`30_Track`, `14_Track` and `10_Track` sit just under Novice's floor. Only `BALANCED` was swept;
a pilot's line changes how it enters a jump.

### The `13_Track` Novice pathology, chased

**Stale since at least 2026-10-13.** Re-run on that date, unchanged
(`where_the_novice_craft_respawns_on_13_track`), the lone Novice craft makes
**0** respawns and 4 laps in 18,000 ticks. It lifts off at index 22 and lands
at 47 every lap, and its liftoff speed is now about 109-111 where this section
measured 87.85. Something in the driver or physics since 2026-09-07 moved it,
and that was not bisected. What follows is the record of the original chase.

Flagged and left for later two sections up: a lone Novice craft respawns
**221 to 349 times** on `13_Track` and never gets past lap 1-3 of 4. Followed
up 2026-09-07, one circuit and one tier at a time, with
`crates/raceplay/tests/novice_respawn_ground_truth.rs`.

**It is one location, not many.** Bucketing every respawn's driver-line-index
by 25-sample ranges, all 347 of 347 respawns in a fresh 18,000-tick run fired
with the driver at index 25-49 - inside `13_Track`'s own authored jump
(indices 19-49, from `the_racing_line_has_track_under_it_where_it_is_known_to`
in `race_ground_truth.rs`). A craft respawning 221-349 times scattered across
a circuit would be a driving-quality question; one respawning that many times
in one place is a single failure repeating, and the airborne-window log says
which one: liftoff at index 22, a 0.88s flight that comes down short at index
44, and then every subsequent window is `liftoff 46, landing 46, duration
~0.75s` - the craft is respawned back into the gap, falls straight through it
again, and repeats for the rest of the run. It never reaches index 50, so it
never completes the jump even once.

**It is the jump, confirmed by a grip sweep rather than by reading the
geometry.** Holding every other Novice axis fixed (`turn_allowed` 0.60,
`mistake_rate`, `reaction_ticks`) and sweeping only `lateral_accel`'s scale -
the same one `Difficulty::grip_believed` sets - on `13_Track` alone:

| `grip_believed` | respawns | laps completed | shield, end-of-run |
| --- | --- | --- | --- |
| 0.30 (Novice) | 347 | 1 | 0.00/95.00 |
| 0.40 | 350 | 1 | 0.00/95.00 |
| **0.48 (Skilled)** | **0** | **4** | 0.00/95.00 |
| 0.60 | 0 | 4 | 2.91/95.00 |
| 0.70 (Elite) | 0 | 4 | 0.00/95.00 |
| 0.85 | 0 | 4 | 0.00/95.00 |
| 1.00 (Ace) | 0 | 4 | 0.00/95.00 |

The threshold sits between 0.40 and 0.48, sharply: nothing in between was
swept, but the jump is either uncleared or clean, with no middle ground seen
at the six points measured. Since `turn_allowed` never moved in this sweep,
the failure is a raw-speed one - a Novice-grip craft's approach to this jump
is too slow to clear it, not a steering or braking artifact from the gap's
geometry confusing the pursuit controller.

**The shield column is end-of-run, not per-lap - per-lap shield was not
measured in this pass**, and it qualifies the headline: six of the seven rows
finish the run destroyed. Clearing the jump stops the respawn loop; it does
not mean the rest of the circuit goes unpunished, the same wall-contact
pressure the S-bend section already measured at Ace. And **`1.00` here is not
a real Ace run** - only `lateral_accel`'s scale moved, so `turn_allowed` and
`mistake_rate` are still Novice's (0.60, `MISTAKE_BASE`). That is why this row
reads `0.00` while the S-bend section's real Ace ends `13_Track` at `39.07`:
different tuning under the same grip number, not a contradiction between the
two tables.

**It is not `Tuning::look_speed`.** Built as `Difficulty::Novice.tune()` would
from a `measured` `Tuning` with `look_speed` set to the pre-2026-09-07 value
of 0.35 and to the current 0.30, both give the same failure: 346 respawns at
0.35, 347 at 0.30. That single-respawn difference is a real effect of a
different trajectory in a deterministic sim, not stochastic noise - but
unchanged either way means "against a healthy 0", not "identical", and 346 is
exactly as broken as 347. The pathology predates the S-bend fix and is
untouched by it either direction.

**It is specific to this one tier-circuit pairing**, not a general Novice
weakness. A fresh sweep, four tiers by all twelve circuits, one lone craft
each, respawns per run:

| circuit | novice | skilled | elite | ace |
| --- | --- | --- | --- | --- |
| 16_Track | 0 | 0 | 0 | 0 |
| 03_Track | 0 | 0 | 0 | 0 |
| 02_Track | 0 | 0 | 0 | 0 |
| 10_Track | 0 | 0 | 0 | 0 |
| 05_Track | 1 | 2 | 3 | 0 |
| 04_Track | 0 | 0 | 0 | 0 |
| 09_Track | 0 | 0 | 0 | 0 |
| 14_Track | 0 | 0 | 0 | 0 |
| 01_Track | 2 | 7 | 1 | 1 |
| **13_Track** | **347** | 0 | 0 | 0 |
| 06_Track | 1 | 0 | 0 | 0 |
| 07_Track | 0 | 0 | 0 | 0 |

Every other cell in the table is single digits - `01_Track`'s own known
respawns (the regression gate's own index-794 one is the `ace` cell here) and
`05_Track`/`06_Track`'s occasional ones, none of them new. `13_Track` at
`novice` is a three-order-of-magnitude outlier sitting alone in an otherwise
unremarkable table, which is what "one authored jump, one tier too slow to
clear it" looks like from above.

**The pilot is unforced in this table** - `run()` never calls
`set_ai_pilot`, so each cell is whichever character `pilot_for_slot` deals
slot 1, the same trap `ai_roll_ground_truth.rs`'s own docs name ("an unforced
lone-craft benchmark measures one of the four and reads as the field's"). It
does not change the conclusion here: the barrel-roll pass that first flagged
this already saw 221-349 respawns on `13_Track` at Novice across *all four*
forced pilots, and `grip_believed` is a shared `Tuning` axis no pilot axis
touches - but a single-pilot table is a narrower claim than "every character",
and it is recorded as one.

**No axis was moved.** Raising `Difficulty::grip_believed(Novice)` from 0.30
to something past 0.48 would clear this jump, but that constant is not free
to spend on one circuit: it is the same one calibrated against the 2026-08-11
play report ("my craft is faster than the AI, first place within a few
seconds"), and 0.30 *is* that report's own number - see
[Difficulty](#difficulty). Moving it to Skilled's value would not be a Novice
fix, it would be deleting the Novice tier's defining trait everywhere else on
the disc for the sake of one circuit's one jump - a number-justified change
serving one row of a twelve-row table, exactly what this project's own rule
warns against. Nothing here justifies it *mechanistically* either: the sweep
shows a threshold, not a reason a threshold that low is wrong in general.

**A separate mechanism question, outside `oag-ai` and left for whoever owns
`crates/raceplay/src/` - measured in part, inferred for the rest, and
labelled accordingly.** `Race::respawn` zeroes velocity and teleports the
craft back onto the racing line nearest where it was lost - which, for a
craft that falls straight through an authored gap, reads as a sample *inside*
the gap. From there, with no speed, it falls straight through again. That
part is read off `crates/raceplay/src/respawn.rs`'s own doc comments, not
observed directly.

What **is** measured: 18,000 ticks over 347 respawns average **51.9 ticks per
respawn cycle**. `RESPAWN_COOLDOWN_TICKS` is 30, so on that average roughly 22
ticks of every cycle run with the cooldown already expired. `respawn()`
zeroes `lost_ticks` on every teleport and `RESCUE_TICKS` (the dwell
`lost_off_the_circuit` requires before it fires) is 90 - nearly double the
51.9-tick average cycle - so the "lost" trigger cannot mathematically
complete its own dwell inside one average cycle here; whatever ends each
cycle, it is something other than that dwell timing out.

The rest is read off the source and **not observed in this pass**:
`respawns_in_a_row` and `respawn_disabled` are private to `Race`, and nothing
in this crate's own tests reaches them without leaving the `oag-ai` lane.
Reading `field.rs`'s tick loop, `respawns_in_a_row` is zeroed the moment the
cooldown reaches 0 and none of `lost_off_the_circuit`/`stalled`/
`reset_zone_touched` are true *that tick* - and since the measured 51.9-tick
average cycle is barely past the 30-tick cooldown when the craft is still
airborne (the 0.75s/45-tick airborne windows are a different interval, timed
from loss of contact rather than from the respawn itself, but consistent with
the fall still being in progress once the cooldown has expired), the zeroing
condition plausibly holds every cycle, which would mean `RESPAWN_GIVE_UP` (5
in a row) never accumulates and every respawn reads as a fresh, non-consecutive
one. **This is a hypothesis from reading the code, not a measurement** - chosen,
not measured, no confidence score - and whoever owns that file should confirm
it before treating it as fact. Fixing the *symptom's cost* (347 down to
something like `01_Track`'s single-digit norm, if the hypothesis holds) is a
`crates/raceplay/src/` question, not this crate's; fixing the *underlying*
jump-clearing failure, if it is worth fixing at all rather than accepted as
"Novice does not clear this jump", is a question for whoever owns that call,
since it trades against the grip calibration above.

### The jump-clearing failure: the mechanism, a real bug that turned out not to be it, and why this is where the chase stops

Followed up further, same day, with `crates/raceplay/tests/novice_jump_ground_truth.rs`.
Three things came out of it: what `grip_believed`'s cliff is actually made of,
a genuine bug the chase turned up that does **not** explain it (measured, not
assumed - see below), and, once both were in hand, a precise answer to
whether anything in this crate can close the remaining gap without moving
`grip_believed`. It cannot, and this section says why rather than leaving that
implicit.

**`grip_believed` is a correlated lever, not a direct one - it works through a
real corner, not through the gap itself.** `13_Track`'s racing line carries a
genuine bend immediately before liftoff: curvature rises to a peak of `0.0125`
at index 13, six indices before the gap starts at 19. That is well inside
[`corner_target`](../../crates/ai/src/driver/pace.rs)'s ordinary territory, so
`grip_believed` throttles the approach exactly the way it throttles every other
corner on the disc - it has no idea a jump follows. Measured directly (not
inferred from the respawn count): a lone Novice craft's actual forward speed at
liftoff (driver-line index 22),

| `grip_believed` | speed at index 22 (units/s) | speed at index 26, still airborne |
| --- | --- | --- |
| 0.30 (Novice) | 87.85 | 87.60 |
| 0.48 (Skilled) | 108.38 | 107.65 |

a 23 per cent difference that reproduces the grip sweep's cliff without
touching the jump at all. **The cliff itself is not a discontinuous grip
effect** - the corner's own target speed is the same smooth `sqrt` function of
`grip_believed` it is everywhere else. What is discontinuous is the *landing*:
the flight this liftoff speed buys lasts about the same span of time whichever
speed it starts from (0.88 s measured at 0.30), so the horizontal distance
covered is continuous in speed while "lands past the gap" versus "lands inside
it and falls through" is a step function of that distance against the gap's
own fixed length. A continuous cause with a binary consequence is exactly what
a sharp cliff looks like from outside - and it is a genuinely sharp one,
**measured, not estimated**, with a fine sweep at `0.01` steps
(`novice_13_track_grip_fine_sweep`) between the coarse sweep's two bracketing
points:

| `grip_believed` | respawns | laps | liftoff speed | first landing index |
| --- | --- | --- | --- | --- |
| 0.41 | 1 | 1 | 101.01 | 42 |
| 0.42 | 1 | 1 | 103.07 | 45 |
| **0.43** | **0** | **4** | **103.76** | **47** |
| 0.44 | 0 | 4 | 104.66 | 47 |
| 0.45 | 0 | 4 | 106.53 | 47 |
| 0.46 | 0 | 4 | 106.41 | 47 |
| 0.47 | 0 | 4 | 107.31 | 47 |

The threshold sits between **0.42 and 0.43**, not the coarse sweep's `0.40`
and `0.48` - a liftoff-speed gap of under one unit per second (`103.07` versus
`103.76`) decides it. Every clean row lands at the same index, 47: past the
threshold, extra grip buys the craft nothing more on this jump, which is the
first sign of a second limit below - see the ceiling test.

**This is not a reason to raise `grip_believed`.** The corner producing the
87.85-vs-108.38 split is ordinary cornering physics, correctly scaled by the
axis that is calibrated against play - see the sweep two sections up. Moving
it would still be spending a constant that governs every corner on every
circuit to fix one gap on one of them.

**The ceiling test: is the corner even capable of the speed this jump needs,
independent of grip?** `Tuning::max_turn_rate` is scaled by `turn_allowed`
too (`0.6` at Novice), and the coarse sweep held it fixed while only
`lateral_accel` moved - so a sweep that never sees a plateau cannot rule out
the yaw term becoming the binding constraint at some grip past what was
tried. `novice_13_track_grip_ceiling` answers it directly: `lateral_accel`
scaled far past anything the fine sweep needed (`1.0`, `5.0`, `20.0`,
`100.0`, all with `turn_allowed` still Novice's own `0.6`),

| `grip_believed` | liftoff speed | first landing index |
| --- | --- | --- |
| 0.48 | 108.38 | 47 |
| 1.00 | 111.21 | 47 |
| 5.00 | 111.21 | 47 |
| 20.00 | 111.21 | 47 |
| 100.00 | 111.21 | 47 |

Speed plateaus at `111.21` from `1.0` on - the yaw term has taken over, and no
further grip buys another unit of speed through this corner while
`turn_allowed` stays at Novice's `0.6`. But `111.21` clears the jump with
7.5 units/s to spare over the `103.76` the fine sweep found sufficient, so
**the yaw ceiling is not what is stopping Novice.** The corner is
geometrically capable, at Novice's own turn-rate degradation, of every speed
this jump needs. What is missing is entirely the **34-unit gap** between
Novice's calibrated liftoff speed (`87.85`, at `grip_believed = 0.30`) and the
`103.76` the threshold needs - a gap `grip_believed` alone closes, and nothing
else in this corner's physics does.

**A genuine bug turned up in the same pass, found first and ruled out
second - reported in that order because that is the order it was learned
in.** `ShipState::time_airborne` was read nowhere in `Driver::drive`. Proven,
not inferred - a unit test (`a_craft_mid_flight_never_brakes_for_the_corner_ahead`,
written before the fix below) built one fixture at `time_airborne = 0.0` and a
second identical in every other respect at `time_airborne = 0.3`, on a corner
tight enough to brake hard on the ground, and the two produced **byte-identical
controls**. The driver braked mid-flight exactly as hard as it braked on the
track, for a corner it had no lateral grip left to use the brake on -
[`pace::throttle`](../../crates/ai/src/driver/pace.rs)'s own doc says what the
symmetric brake buys: "how much cornering grip the deceleration is bought
with". Off the ground there is no cornering grip to buy, so every tick of that
brake was a pure loss of the forward speed a landing needs, for nothing - in
general. **The fix**: when `state.time_airborne > 0.0`, hold full thrust and
skip the corner-based brake entirely, the same way the existing
mistake-injection branch already does for a driver "sailing through" a missed
braking point. Chosen, not measured, no confidence score - this is the
driver's own behaviour, not a recovered one, and defensible on mechanism
alone: a brake that buys cornering grip is not a sensible command to issue
when there is no cornering grip in play.

**It does not touch `13_Track`'s own pathology, and that is measured rather
than assumed.** Before and after this exact fix, same seed, same tuning,
same 18,000 ticks: `347` respawns both times, the *same* first liftoff
(index 22) and the *same* first landing (index 44, 0.88 s flight). The
symmetric brake this fix removes was never actually engaging during this
particular flight - the look-ahead window during those ticks never reached
a curvature the reduced Novice speed was already under, so there was nothing
for the fix to remove here. The bug is real and the fix is kept (it is a
correctness fix independent of this pathology, and the regression gate below
confirms it costs nothing), but it answers a different question than the one
this section is chasing.

**Tier x circuit table, before and after the airborne fix** (respawns per
run, four tiers by twelve circuits - the coarse grid, pilot unforced, same
caveat as before):

| circuit | before (n/s/e/a) | after (n/s/e/a) |
| --- | --- | --- |
| 16,03,02,10,04,09,14,07_Track | 0/0/0/0 | 0/0/0/0 |
| 05_Track | 1/2/3/0 | 1/**3**/3/0 |
| 01_Track | 2/7/1/1 | **3**/**5**/1/1 |
| 13_Track | 347/0/0/0 | 347/0/0/0 |
| 06_Track | 1/0/0/0 | 1/0/0/0 |

Two single-digit cells moved (`05_Track` skilled `2->3`, `01_Track` novice
`2->3` and skilled `7->5`) - a real behaviour change from removing a bug that
*was* live somewhere on those two circuits, even though it is inert on
`13_Track`. Nothing moved outside the single digits the pre-existing table
already had, and the tier that matters for the regression gate - Ace - is
unchanged on every circuit, `01_Track` included.

**The regression gate,
`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`,
before and after, quoted verbatim:** all twelve circuits clean lap both times;
`01_Track`'s one respawn stays at index **794** both times; `13_Track` clean
laps at `37.5s` both times (`0` respawns for the Ace tier this gate runs, same
as always - the pathology is Novice-only).

### Why the chase stops here: no lever left in `oag-ai` that is not `grip_believed` itself

Three things are now measured, not assumed: the mechanism (a real corner,
ordinary physics), the precise threshold (`grip_believed` between `0.42` and
`0.43`, not the coarse `0.40`/`0.48`), and that the corner is geometrically
capable of the needed speed at Novice's own turn-rate degradation (the
ceiling test, `111.21` against a `103.76` requirement). What that leaves is a
plain gap: Novice's calibrated liftoff speed through this corner is `87.85`;
clearing the jump needs `103.76`. Nothing between those two numbers is a
controller bug - the corner is driven correctly, just slower than this one
jump wants, because that is what `grip_believed(Novice) = 0.30` is *for*.

**A jump-aware rule was considered and not built, and the reason is
concrete rather than a preference.** [Question 4 of the brief](#the-13_track-novice-pathology-chased)
asks whether a driver that "knows it is approaching an authored jump" would
be defensible. It would be, in principle - but `oag_ai::Line` carries no
signal to build it from. Checked directly, not assumed: the racing line's
own height barely changes across the whole gap (`20.36` to `20.64` world
units over indices 19 to 49, out of a full circuit that climbs and descends
far more than that everywhere else) and the corridor stays a normal width the
entire way across (`left`/`right` within a unit of the samples either side).
There is nothing in the geometry `oag-ai` can see that marks this stretch as
a jump rather than an ordinary straight, and the collision-based test that
*does* know (`the_racing_line_has_track_under_it_where_it_is_known_to`) lives
outside this crate's dependency graph by design - `oag-ai` depends on
`oag-core` and `oag-physics` and nothing that can run a raycast against
loaded track collision. Wiring that signal through would mean adding a
producer in `crates/raceplay/src/spline.rs`, which is this pass's another
lane, not this crate's. A `Line` field with nothing to populate it is a dead
API, not a fix.

**So: accepted as "Novice does not clear this jump", per the brief's own
allowance for that outcome.** `Difficulty::grip_believed` is untouched at
every level - Novice keeps every other circuit's identity exactly as
calibrated. The `crates/raceplay/src/` respawn-cooldown hypothesis flagged
above is also untouched - it was never load-bearing for either finding here,
and whoever owns that file should still confirm or refute it on its own
terms; fixing it would very likely take `347` down toward the single-digit
norm every other cell in the table already shows, without touching why the
first landing falls short.

### What a driver can see of the grid

`oag_ai::Field` is three optional rivals - the nearest **ahead**, the nearest
**behind**, and one **alongside** - plus this craft's own race position.
`RaceSim::field_for` builds it; the driver is handed it the same way it is handed
its line, because `oag-ai` depends on `oag-core` and `oag-physics` and on
nothing that knows what a race is.

Three things about the shape of it:

- **Two geometries, because they disagree.** `gap` and `offset` are measured
  along the track, out of `oag_race::Standing::distance`, so they count laps and
  stay meaningful round a bend - that is what a decision about yielding wants.
  `range` and `cos_bearing` are the straight-line geometry, which is what a
  projectile flies through. The bearing is a **cosine and never an angle**; the
  transcendental is forbidden.
- **`Field::EMPTY` when the track has no closed ring.** A guessed gap would put
  a craft half a lap away in the mirror and have a driver defend against it.
- **Alongside is exclusive.** A craft level with this one is not something to
  defend against or lift for; it is something not to touch.

Three axes spend it:

| Axis | What it does |
| --- | --- |
| `courtesy` | move **away** from the side a craft behind is on |
| `defence` | move **toward** it, covering the line |
| `caution` | lift off - never brake - for a craft close ahead |

**Two budgets, because the two halves fail differently.** A block is capped
tightly: provocation can push `defence` to nearly twice the whole aim budget on
its own, and an uncapped version was reported from play as opponents turning
almost ninety degrees into the player, hitting them, and then hitting a wall - a
block that costs the blocker more than the blocked. A yield gets a looser rein,
because moving *away* from somebody can never swerve into them, but not the whole
corridor either: a craft that hands over the entire track is not being
courteous, it reads as having given up. Enough room to be passed in.

That distinction was learned twice. The first version of the close-range gate
switched off the whole term below fourteen units, and since a packed grid is
permanently inside fourteen units, craft stopped getting out of each other's way
at the only range where it matters. They bumped instead, and the field lost
about an eighth of its pace. Only the **blocking** half stops at close range.

**Courtesy and defence are one signed number, not two terms.** They are opposite
signs of the same quantity, and as two separately gated terms they fight and the
craft jitters between them; as `defence - courtesy` a pilot simply sits somewhere
on the axis. It is continuous in the gap, so it needs no slew limiter and no
state on the driver - it fades in as a rival closes and out as it drops away.

It will not act mid-corner. Blocking where the corridor is a couple of metres
wide and both craft are at the grip limit is how two craft end up in the
scenery, so the same normalised `bend` the inside line uses gates it to zero.
And a rival dead astern has an offset whose sign is rounding noise, so inside a
deadband the side comes from the corner instead - yielding toward its outside,
where an overtaker least wants to be.

`caution` **lifts and never brakes**, because braking hard mid-corner spends the
grip that was holding the corner: the cure would put the craft in the scenery
rather than into the back of a rival. It is here rather than in a later stage
because courtesy and defence both sometimes move craft *toward* each other, and
nothing else in this controller reacts to a closing gap at all.

**A trap this cost, worth knowing before writing another fixture.**
`Body::right` is `orientation * X`, and the disc's own `sample.lateral` points
the same way - but every synthetic corridor in the crate was built as
`Y.cross(along)`, which is the driver's **left**. With symmetric bounds nothing
notices, and nothing did, until a term needed the sign of an offset and yielded
the wrong way. The fixtures now use `along.cross(Y)`.

**And the built-ins have to disagree, not merely declare.** Zeroing `courtesy`,
`defence` and `caution` on all four pilots was tried and every test in the crate
still passed, because the unit tests build a `Personality` by hand and never go
near a pilot. Two tests came out of that: one comparing two variants of one
pilot that differ *only* in the social pair, and one asserting the shipped table
actually spreads across it.

`shy`'s yielding is what those axes are for.

### Being provoked, and shoving

Two more axes spend the same view. `ram` is how readily a driver throws the
craft sideways at a rival level with it, through `ShipControls::sideshift` -
which the physics has implemented in full, so this is a decision rather than a
mechanism. `provocation_ticks` is how long being overtaken stings for.

`Driver` grows two integers for it, and stays `Copy + Eq` because it lives in
the world snapshot: `place`, the position it held last tick, and `provocation`,
a countdown. **A place that got worse is a craft that was just passed**, which
is the whole detector; `0` means nothing has placed this craft yet and is
deliberately not read as first, or the whole grid would be provoked on the tick
the standings first resolve. A countdown rather than a level with a decay rate,
because a rate would be an `f32` on a type that must stay `Eq` - so how
provokable a pilot is becomes how many ticks an overtake adds, which is the same
knob from the other end.

**Provocation scales covering and ramming. It does not touch `commitment`.**
That is the tempting one and the wrong one: the axis is documented as the one
where over what the hull can hold is a driver in the wall, and an angry AI that
drives into the scenery reads as a bug rather than as character. Being cross
changes what a driver does to other craft, not what it asks of its own.

The decision is rolled against `noise::roll`, which is **independent per tick**
where `wobble` is smooth on purpose - a gate driven off a drift fires in long
runs rather than at a rate. It takes a stream index so ramming and firing are
not the same coin landing twice, and like everything else here it draws from the
craft's own seed rather than from `World::rng`, which would move every later
pickup roll.

Four conditions gate a shove, and the last is the one that is easy to forget:
the physics' own `shift_lockout` must be clear (**not** a second cooldown on the
driver, which would be a second source of truth drifting out of step with the
first), no shift already running, a rival actually alongside, and **corridor room
on the side being shifted toward**. A ram that puts the rammer into the wall is
not aggression, it is a bug with a personality.

#### The clearance gate asked the wrong question, and the wrong number

**Reported from play 2026-08-24 as "the AI steers into me and puts its nose in
the wall".** The mechanism was already right - a ram has been a
`ShipControls::sideshift` since it landed, never a steering command, and nothing
in this controller ever aims a craft at another one. What was wrong was the gate
in front of it, in two ways at once.

**It measured the room from the line rather than from the craft.**
`Frame::room` answers "how far may the *line* go this way", and a craft is
hardly ever on its line - `drift` puts it off, a corner puts it off, the last
shove it took puts it off. Measured on `16_Track` before the fix: a shove fired
with 3.13 units of corridor to its left while the craft was already 11.67 units
past that edge.

**And it asked for three units, when one shift covers about eight.** A sideshift
is `handling.airbrake.sideshift` as a force for
`oag_physics::airbrake::SIDESHIFT_DURATION`, and on Pulse that is `450` against
a mass of `1` - the most violent lateral event in the game. Measured over six
seeded elite races on `16_Track`, a craft that throws one reaches a **median 8.2
units** across the corridor before its own grip and steering claw it back, p90
12-15, with a tail past 20 when the shove connects and the contact throws it
further.

How often the rammer ended up outside the corridor edge it shifted toward (all
four rows measured before the ram was narrowed to the player, below):

| room measured from | clearance | shifts | ended outside |
| --- | --- | --- | --- |
| the line | 3.0 | 208 | 54 (26%) |
| the line | 12.0 | 123 | 25 (20%) |
| the craft | 3.0 | 223 | 56 (25%) |
| **the craft** | **12.0** | **138** | **11 (8%)** |

**Neither half does much alone**, which is why both landed together: at three
units, where the room is measured from hardly ever changes the verdict, and
asking twelve of the *line* still lets a craft already ten units out shift
further out. Past 12 the sweep keeps improving - 16 gives 4 of 72, 20 gives 0 of
20 - but by making a ram rare rather than by making it safe.

#### And a ram may only target the player, because a clump of AI spirals

**Reported from play the same day**, once shoves started landing: opponents
shoving *each other* in a clump does not settle. The shove provokes, and
`Driver::stew` turns provocation into appetite for the next one, so three or
four craft running together feed each other until the group is off the racing
line - a positive feedback loop between `stew` and `ram` with nothing damping
it. From outside it reads as a pile-up that will not stop rather than as racing.

`ram` now returns `None` unless `Field::alongside` names **slot zero**, the same
player-slot convention `Driver::for_slot` already runs on. Two other dampers
were available and both are worse. A cooldown longer than the physics'
`SIDESHIFT_LOCKOUT` would be a second source of truth beside a timer already in
the snapshot, which is exactly what gating on `shift_lockout` exists to avoid. A
"not while several rivals are near" gate needs a count `Field` does not carry,
and would let the loop run right up to its own threshold. Aggression toward the
player is the part that was wanted, and `Field::alongside` already carries the
slot, so it costs nothing.

**The cost, recorded rather than hidden**: the field no longer shoves itself, so
an opponent battle mid-pack is quieter than it was, and a ram fires about a
fifth as often - 27 shifts across six three-minute races against 138. Wire it
back the day something damps the loop. The honest damper is the victim's
provocation being *spent* by the contact rather than only added to, and
`Race::resolve_craft_pairs` already computes the contact that would do it.

**Two remainders, recorded rather than chased.** The gate reads the corridor at
the craft's *current* index, and the shift plays out over a second in which the
craft covers a hundred units downtrack into a corridor that may have narrowed.
And a shove that connects hands the rammer whatever `oag_physics::pair::resolve`
gives it, which is not the driver's to gate - those are most of the 8% that
remain. Also: `RAM_CLEARANCE` is measured against **one hull**. The reach scales
with `handling.airbrake.sideshift / mass`, a physics quantity `oag-ai` cannot
see - `Context` carries a line, a tuning, a pilot and a field, and no handling.

**What a ram does not do**, and this is worth saying plainly:
`Race::resolve_craft_pairs` discards the `PairContact` it computes and nothing
arms `stun_timer`, so a ram **shoves and nothing else** - no stun, no damage, no
score, no spark. Its payoff is purely positional. The natural follow-on is three
lines: bump the *victim's* provocation off the contact that is already being
computed, which would make the feature social in both directions.

### The field only got round two circuits in twelve

**Found 2026-08-11, and it had been true the whole time.** `Driver::drive`
locates a craft with a 48-sample *window* around its last index - deliberately,
so a circuit that passes over itself cannot make a craft latch onto a stacked
section - and `Driver::index` started at **zero**. A grid sitting at sample
2,500 therefore never found itself, and steered at whatever piece of track it
believed it was on.

It went unnoticed because every test on this page runs the default circuit, and
the default circuit's start line happens to sit near sample zero. Measured
across the disc's twelve circuits, one craft alone for a minute each:

| | before | after |
| --- | --- | --- |
| circuits where the craft never got going (300-900 units travelled) | **six**, one of them grinding itself to destruction | none |
| circuits starting more than 280 units off their own racing line | eight | none |
| circuits where a lone craft completes a lap | two | **five** |

The fix is one line - seed the index with a search over the whole line at spawn,
where the cost is paid once - and
`race_ground_truth::every_craft_starts_on_its_line_on_every_circuit` is the test
that was missing.

### Nothing recovered an opponent that left the circuit

**Found 2026-08-12, chasing the seven circuits the fix above did not reach.** On
those the craft was covering seven to eleven thousand units a minute at racing
speed while sitting thousands of units from the sample its driver believed it
was on. The obvious reading - that the racing line was built wrong, since
`Spline::from_track` concatenates every path in file order - is **wrong**, and a
probe killed it in one run: every circuit on the disc carries two or three
paths, the working ones included, and a healthy craft crosses path boundaries
with the index following it and a residual of three to nine units throughout.

What the probe actually showed is a craft leaving the geometry and *continuing
in a straight line for the rest of the race* - eight thousand units in fifty
seconds, off-track distance and residual growing together. Two mechanisms were
missing, not one:

1. **`Race::respawn` was the player's alone.** The code said so in a comment.
   Nothing on the grid but slot 0 could be put back.
2. **A `Reset` volume cannot catch a craft receding into open space.** With
   per-slot respawn wired in, the twelve circuits produced **zero** respawns
   between them: there is no authored geometry out there to touch.

So there is a second, **invented** trigger next to the reset volumes -
`RESCUE_HALF_WIDTHS`, eight times the track's widest half-width, held for
`RESCUE_TICKS` (a second and a half) - keyed on the distance from the craft to
the sample *its own driver* believes it is on. That measures the thing that went
wrong rather than a proxy for it, and it costs one distance per craft per tick
instead of a search of the whole sample table. It is ours under
[ADR-0006](../architecture/adr/0006-no-copyrighted-content.md); nothing in the
RE tree describes what the original does here.

| | before | after |
| --- | --- | --- |
| circuits a lone craft completes laps on | five | **nine** |
| circuits with a **clean** lap (no recovery) | five | five |

**The clean-lap number deliberately did not move**, and that gap is the finding.
Four circuits now complete every lap and never manage one without being
recovered. A lap the craft had to be rescued during is not a lap it drove, so
the benchmark counts them separately and the respawn count is the
driving-quality metric: on an empty circuit at the top difficulty a competent
driver should never need recovering at all. The rescue is a safety net for a
race with seven other craft shoving, not a fix for a driver that flies into the
scenery.

Three circuits - 05, 14 and 07 - still never registered a second lap at this
point, and 07 did it *without being rescued once*. All three are the circuits
whose spline carries three paths rather than two, which was the lead the next
section followed: two of the three were an AI line built out of a path the lap
never drives, and the third turned out to be a beached craft.

`a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` carries both
ratchets so neither number can quietly fall, and
`an_opponent_that_flies_off_the_circuit_is_put_back_on_it` pins the rescue
without needing the disc.

### And nothing recovered the player either

**Found 2026-08-17, from a hand-driven lap.** A player took a Turbo onto a crest
on Vertica reversed (`14_Track`), left the circuit at about 240 units per second
and fell for the remaining eight seconds of the log - distance to the spline 59,
147, 227, 355, 521, 666, 802, 954, height down to -866 - with no recovery of any
kind. The race did not end and could not continue.

The two mechanisms above were per-slot by then, but only one of them applied to
slot 0: the player had the authored `Reset` volumes and nothing else.
`Race::lost_off_the_circuit` cannot be reused for the player, because it measures
the craft against the sample its own *driver* believes it is on and nobody
steers the player's craft - `driver.index` sits wherever it was left.

**The `Reset` volumes were assumed to be the player's net, and they are not.**
Counted for the first time here, across ten circuits in both directions:

| circuits | `Reset` colliders |
| --- | --- |
| `06_Track`, `14_Track`, `16_Track` | **0** |
| `01`, `04`, `07`, `09`, `13` | 1 |
| `03` | 3 |
| `05` | 7 |

Three circuits author **none at all** - including `16_Track`, the default, and
`14_Track`, the one the failure was reported on, and `06_Track`, the circuit this
page already records a human falling through. On those, a craft that leaves has
nothing to touch by construction, and no amount of work on the reset path could
have recovered it.

So slot 0 gets a trigger of its own, `Race::lost_off_the_track`: the **true**
distance to the nearest spline sample, past `PLAYER_RESCUE_HALF_WIDTHS` (two
half-widths) for `PLAYER_RESCUE_TICKS` (three quarters of a second). Both are
ours, both were measured before they were chosen, and both differ from the
opponents' pair because the quantity is different - a true distance rather than a
believed one. One autopiloted craft alone on ten circuits at ace, 6,000 ticks
each, peaked at **0.74 half-widths** on the worst circuit and 13.7 units on
`13_Track`, the one with the authored jump: a circuit's racing line runs *through*
its jump, so a craft in the air over one is near the spline rather than far from
it. Two half-widths is between 2.7x and 5.8x the worst healthy excursion.

Where the craft is put back is **latched**, not reconstructed: `Race::last_on_track`
is the last sample the craft was within the threshold of. By the time the dwell
expires the craft is hundreds of units below the circuit, where the nearest
sample can belong to a different part of it - which is
[the same trap](#wrong-answer-one-the-rescue-index-reconstructed-backwards) the
opponents' side already paid for once.

Measured after: thrown off `14_Track` reversed at 240 units per second, the craft
peaks 119.5 units out and is back within 4.0 units of the spline ten seconds
later. On `05_Track`, where a craft leaves unprompted, the peak falls from
**7,983 units to 193.7**.

**What the player deliberately does not get is the stall rescue.** Being
teleported off a wall one is scraping along, while holding the throttle, is a
thing done *to* a player rather than for them, and a human who is wedged can see
it and back off - which is exactly what an opponent cannot do. The consequence is
visible on `05_Track`: the craft is recovered when it leaves and still does not
lap, because that circuit's line runs above its own collision surface and the
craft beaches. That is the open thread the section below records, not a gap in
this one.

`crates/raceplay/tests/off_track_rescue_ground_truth.rs` carries all of it against
the disc; `race/tests/respawn.rs` pins the trigger, the control and the latch
without needing one.

### Where a craft comes off: two wrong answers and the measurement that settled it

**Read this section as a record of method, not just of a finding.** The
conclusion changed twice, both times because the measurement was of the wrong
quantity, and the two wrong answers are more instructive than the right one. The
answer is at the bottom: craft come off **at the path boundary**, which is where
the first pass said they did, for a reason it had not established.

#### Wrong answer one: the rescue index, reconstructed backwards

Recording each rescue against the driver's index gave one tight cluster per
circuit - 06 at 1520-1522 on all six of its rescues. The rescue fires
`RESCUE_TICKS` after the craft leaves, so the index at the rescue is not the
index it left at; subtracting an estimated 325-sample flight put 06's cluster on
its path boundary at 1196, and that arithmetic became "craft come off at the
seam". **The arithmetic was not sound.** The flight offset is not a constant: it
is however far the index keeps advancing while the craft is airborne, which
depends on the craft. A right answer reached this way is still a guess.

#### Wrong answer two: distance from the line

Watching the craft leave, rather than reconstructing it - a lone Ace, every
circuit, recording the driver index the first time the craft is more than **two
max half-widths** off the line point its own driver is standing on:

| circuit | path boundary | left the corridor at | laps cleanly |
| --- | --- | --- | --- |
| 16 | 1752 | never | yes |
| 03 | 1748 | never | yes |
| 04 | 1684 | never | yes |
| 13 | 1524 | never | yes |
| 10 | 132 | 336-381 | yes, and is rescued 5× |
| 06 | 1196 | 1290-1291 | no |
| 02 | 1160 | 1274-1357 | no |
| 09 | 964 | 1106-1123 | no |
| 01 | 1764 | 114-118 | no |
| 05 | 1016, 2048 | 195-283 | no |
| 14 | 892, 1784 | 823 | no |
| 07 | 992, 1984 | **never** | no |

This says nothing leaves at a boundary: 06 94 samples past its own, 02 114 past,
09 142 past, 01 at 118 with its only boundary at 1764. **It is also wrong, and
for the same reason as the first.** A threshold on distance is crossed when the
craft has *finished* leaving, and a craft that has already been falling for a
second and a half has carried its index a long way with it. The number is real;
it just does not date the event.

One fact from this pass survives and is worth keeping: every path ends in
near-coincident samples - steps of 0.6, 0.3, 0.1 into the boundary against a
1.50-unit median - on all twelve circuits including the four that never put a
wheel wrong. Degenerate tails alone are harmless.

#### The one ordering fault that is real: a path the lap never drives

The same probe found something else, and it is a different bug wearing the same
clothes. Three circuits carry **three** paths where the rest carry two, and on
all three the lap ring walks only two of them:

| circuit | paths in file order | paths the ring walks | step from path 0 into path 1 |
| --- | --- | --- | --- |
| 05 | 0, 1, 2 | 0, 2 | 816 units, `cos -0.36` |
| 14 | 0, 1, 2 | 0, 2 | 1,249 units, `cos -0.89` |
| 07 | 0, 1, 2 | 0, 2 | 1,160 units, `cos -0.97` |

Path 1 is the other branch of a split. `Spline::from_track` concatenates every
path in file order, so the AI line spliced a stretch of track the lap never
drives into the middle of the lap - and pointing the wrong way. A driver
reaching the end of path 0 finds its next thousand samples a kilometre away, its
48-sample window cannot follow, and the index sticks. **These three circuits are
exactly the three that never register a second lap**, and 07 does it without
being rescued once: it is not flying off, it is stuck at sample 991 going
nowhere.

The fix is to walk the lap ring rather than the file, `Race::ai_order`: the AI
line is the ring's paths in travel order, and a path the ring never walks is not
in it. `Course::path_order` supplies the sequence; the mapping scans the sample
table per path rather than assuming `Course` and `Spline` resample identically,
because they carry a `STEPS_PER_SEGMENT` each and a mapping resting on those
being equal would break silently if either moved.

**Two index spaces exist from here on**, and conflating them is the bug this
introduces if it is done carelessly. `driver.index` indexes the racing line;
`Spline::nearest` returns a sample index. `RaceSim::ai_sample` is the only bridge,
and it wraps, because the caller asking for the sample after this one is asking
a lap question - `ai_order[i + 1]`, never `ai_order[i] + 1`, which at the end of
a path is somewhere else entirely. `Race::respawn` speaks the sample table's
space for both its callers, since the player reaches it from `Spline::nearest`.

What it was worth, against the same solo benchmark:

| | before | after |
| --- | --- | --- |
| circuits completing a lap | 9 | 11 |
| circuits managing a *clean* lap | 5 | 6 |
| 07 | 1 lap, never rescued, stuck at 991 | 4 laps, clean 48.5s |
| 14 | 1 lap | 4 laps, still no clean one |
| 05 | 1 lap | 1 lap |
| the other nine | - | **identical**, to the lap time, the respawn count and every loss index |

That last row is the check that matters: on those nine the mapping is the
identity permutation, so anything moving there would have meant the bridge was
wrong. Nothing moved.

**05 did not improve, and it is not a line fault.** Its line is now the ring's
2,976 samples against a 2,976-point course, so the ordering is right. Traced
tick by tick, the craft drives into the scenery around index 590, ends up
grounded doing two units per second, decays to zero, and sits there for the
remaining seventy seconds of the run. It is 70 units off its line and the rescue
triggers at 336, so nothing recovers it. **A craft that has stopped making
progress has no recovery at all** - the rescue asks "is it far from its line",
which a beached craft is not. That is a missing mechanism rather than a tuning
question, and it is the next one.

##### Built 2026-08-17: a second dwell, on speed rather than distance

`RaceSim::stalled` counts consecutive ticks on which a craft is **stopped, asking to
move, and has not finished**, and puts it back after `STALL_TICKS`. All three
terms are load-bearing and each excludes a craft that is stationary for a good
reason.

**The threshold was measured before it was chosen, and the separation is total
rather than a margin.** A lone opponent on each of the twelve circuits at each of
the four difficulties, counting the longest unbroken run below several speeds
with the full gate applied:

| cell | longest run under 1 unit/s | longest run under 5 units/s |
| --- | --- | --- |
| novice `05_Track` | **1,215** | 3,634 |
| novice `07_Track` | **266** | 698 |
| skilled `07_Track` | **0** | 267 |
| every other cell | **0** | 3-11 |

The two beachings are the only cells that spend *any* consecutive time below one
unit per second, so `STALL_SPEED` is 1.0 and `STALL_TICKS` is 120 with room on
both sides. The five-unit column is what rules out the obvious wider threshold:
it would also catch skilled `07_Track`, a craft crawling through a slow section
and recovering by itself in four and a half seconds, and rescuing that one would
cost a clean lap on a circuit that manages one today. The three-to-eleven-tick
runs in the last row are the standing start.

The **thrust** term was measured too rather than assumed: the throttle reads a
full 100 on every tick of both real beachings, so the gate holds continuously
through the thing it has to catch. And the **finished** term is not theoretical -
a craft that has taken the flag coasts to a halt and stays there, measured at
2,242 consecutive ticks on `05_Track` at ace, which is the longest apparent stall
on the whole disc and is not a stall at all.

**What it is worth, and what it is not.** novice `05_Track` goes from 1 lap to 2
and its longest motionless spell from 1,215 ticks to the 119 the threshold
allows; novice `07_Track` gains a recovery it needed. **The Ace benchmark is
byte-identical** - same lap times, same two respawns, same loss indices - because
no healthy craft ever meets the condition. But it does not fix `05_Track`: every
place the rescue fires is inside or immediately before a documented run of line
samples with nothing under them (05 at driver indices 116, 634 and 159 against
the measured run at 161-211; 07 at 2373 against 2364-2376), so the craft is put
back and comes off again in the same place. **The line running above the surface
is the cause and it is still open**; this bounds the symptom.

2026-12-25: a craft that shuffles or bounces on one spot never met this dwell. It has one of its
own now ([A craft pinned in one place](#a-craft-pinned-in-one-place-2026-12-25)), and a craft that
comes off again in the same place is put down past it the third time
([The third fall at one place](#the-third-fall-at-one-place-2026-12-25)).

One limitation this buys, stated rather than discovered later: an opponent that
ends up physically on the split's other branch now has no line beneath it at
all. That is strictly better than stalling at the seam, and the rescue net
catches it, but it is a gap.

#### The measurement that settled it: watch contact, not distance

**Found 2026-08-12, and it moves this out of the AI entirely.** Tracing 06
through its departure showed the craft is already 22 units *below* its own line
at index 1240 and falling - `grounded` at zero, thrust at zero, speed climbing
109 to 151 while it drops. Of the 23 units it is off the line, 22 are vertical
and 6 lateral against a 70-unit half-width. It is not cornering wide. It is
falling straight down through where the track should be.

So the useful detector is not distance from the line but **loss of contact**:
the driver index at the last grounded tick before a flight of a second or more.
That reads much earlier than the corridor test - 06 at 1230 rather than 1290 -
and every failing circuit shows the same signature, a fall of 500 to 780 units:

| circuit | boundary | last contact | falls |
| --- | --- | --- | --- |
| 16, 03, 04 | - | never leaves the ground | - |
| 13 | 1523 | 20 | flies 60 ticks, **lands**, laps cleanly |
| 01 | 1763 | 78 | 510-550 |
| 05 | 1015 | 215 | 500-660 |
| 07 | 991 | 268 | 680 |
| 10 | 131 | 137 then 345 | first flight lands; the second falls 500-690 |
| 14 | 891 | 762 | 750-775 |
| 09 | 963 | 1026 | 570-600 |
| 06 | 1195 | 1230 | 600-710 |
| 02 | 1159 | 1232 | 625-720 |

This reads 35 to 73 samples past a boundary rather than 94 to 142 - closer, and
still not it, because sixty ticks of no contact is itself a delay. The version
that finally dates the event is the tick trace below, which reads the *first*
tick of lost contact and puts 06 at 1195 against a boundary at 1195.

`the_racing_line_has_track_under_it_where_it_is_known_to` then casts down the
surface normal at every sample of the line, one probe reach either way, which is
what a craft's own antigravity probes hold onto. **Nine of the twelve circuits
have a stretch of racing line with nothing under it**, each one a single
contiguous run, and the three with none - 16, 03 and 04 - are three of the
circuits that never lose a craft. A second cast sixty reaches deep splits the
result in two:

- **Nothing down there at all**: 13's 31 samples and 40 of 10's 72. That is an
  authored **jump**, and 13 flies it, lands and laps cleanly, which is what a
  jump is supposed to look like.
- **A surface, one to sixty ride-heights below**: 09's 55, 02's 70, 14's 82,
  05's 134, 01's 12, 07's 13. Not a gap in the track - a racing line running
  *above* the track.

**Three of those runs start within eight samples of a path boundary** (09 at 967
against 963, 02 at 1167 against 1159, 06 at 1196 against 1195), and that is the
lead the tick trace below cashes in.

Reading what is actually down there settles the first split. On a healthy stretch the cast finds `Floor` at **half a ride height
below the line**, everywhere, on every circuit. On 13's 20-48 it finds nothing
within sixty reaches - an authored jump. On 09's 967-1021 it finds a `Wall` at
the first sample and then `Floor` sinking to 4.8 ride heights and climbing back
over sixty samples: a dip the line flies straight over. **But 06's notch is a
single sample at 1196 with `Floor` at 0.5 either side of it**, and 06 loses its
craft at 1230, where the floor is exactly where it should be. So the unsupported
stretches are real and previously unmeasured, and they are *not* where the craft
comes off.

**Where it does come off is the middle of the track.** At the tick contact is
lost, on every failing circuit, the craft is comfortably inside its own
corridor - 06 at +0.3 in a corridor running -23.3 to 0.0, 09 at +0.7 in -16.0 to
10.8, 02 at +2.9 in -11.9 to 12.1 - at ordinary racing speed, with `Floor` half a
ride height beneath it. Then it is airborne for three hundred ticks and seven
hundred units down. The floor half a ride height beneath it is the last floor
there is: one tick later it is gone.

So it is neither cornering wide nor driving off an edge. **A craft stops being
held by a piece of circuit it is driving straight down the middle of, and that is
a physics or collision question rather than an AI one.**

#### What the tick trace says: the floor drops away at the path boundary

Casting straight down from the craft itself, every tick, through 06's departure -
and the same shape appears on 02 and 09:

```
i1195  moved 1.16  grounded 0.50  floor below   4.0
i1195  moved 1.17  grounded 0.50  floor below  12.3
i1195  moved 1.18  grounded 0.50  floor below  25.5
i1195  moved 1.18  grounded 0.50  floor below  27.9
i1195  moved 1.21  grounded 0.00  floor below  27.1
```

**The floor goes from four units under the craft to twenty-eight over five units
of travel.** 02 goes 3.8 to 39.4 in one tick, 09 goes 4.6 to 29.5. All three are
at the path boundary: 06's is 1195/1196, 02's 1159, 09's 963.

Then the craft glides - descending a fifth of a unit a tick, nowhere near fast -
and closes on that lower surface, 27.9 down to 16.0 by index 1218. **And then at
1244 the cast returns nothing at all.** It has flown past the end of whatever was
down there, and from that point it accelerates into open air: 2.7 units a tick,
speed 163, for the rest of the race.

Three things that follows from this, and one that does not:

- **It is not falling *through* a floor.** Every cast agrees the surface is
  genuinely absent, before and after the craft passes.
- **It is not a jump the physics fails to complete.** The hole at 1196-1200 is
  five samples, about seven units - a tenth of a second at the speed the craft
  is doing. It descends 0.2 units crossing it. There is nothing to clear.
- **It is not a missing magnetic floor.** `Surface::MagFloor` is decoded,
  hoverable, and `oag_physics::maglock` gates on it. It is also heavily used:
  1,730 of 03_Track's line samples sit over MagFloor and 03 laps perfectly
  cleanly, as does 16 with 346. Meanwhile 04, 10, 13 and 14 have **no** MagFloor
  collider at all, and 04 is clean while the other three are not. The surface
  kind does not sort the circuits.
- **What is not explained**: the track is back at its normal height five samples
  later, and the craft only sank 0.2 units - so why it never regains contact.
  One lead: at its last contact the craft sits at lateral `+0.3` in a corridor
  running `-23.3` to `0.0`. 06's authored AI corridor there is entirely to the
  *left* of the line, and the craft is marginally outside its right bound.

**2026-09-29: the driver reads a bend over one of these runs as straight.**
Chosen, not measured (decision: opponents obey the player's physics
and drive smarter). `oag_ai::Line::with_unsupported` carries the same cast as a
per-sample mask, and `Line::curvature` returns zero for a chord touching a masked
sample: over a gap the craft is flying, not steering. It was `01_Track`'s lip
(samples 31-42) that asked for it - read in 3D its 60-degree pitch was a
0.075 rad/unit corner and the Ace crawled off it at 20 u/s every lap, where the
original's field flies it at 69-111. See
[leaving-the-track.md](leaving-the-track.md#what-landed-2026-09-29-branch-sunk-craft-2).

#### The decoder drops nothing, and the spline is above the track

Two measurements settle it, and the second retracts the retraction above.

**Every triangle in the file reaches the collision world.** 06_Track decodes
three nodes - Floor 3,178 triangles, Wall 1,836, MagFloor 520 - for 5,534, and
the world holds 5,534. 09_Track: 5,833 and 5,833. Nothing is dropped, so the
missing floor is not a mesh this repository failed to load. (That rules out a
dropped mesh, not a misplaced one: matching counts do not prove the vertices
land where the original puts them.)

**The craft comes off at the path boundary after all.** Printing the line's own
height through 06's join:

| sample | y |
| --- | --- |
| 1190 | 15.3 |
| 1194 | 14.2 |
| **1196** | **1.8** |
| 1198 | -1.5 |
| 1200 | -5.0 |
| 1204 | -7.7 |

The line **drops 12.4 units between 1194 and 1196** and keeps diving. That is the
same discontinuity the first pass on this page called out and the second pass
retracted: `across 14.78, cos 0.79`. The retraction was wrong, and it was wrong
because both corrected measurements - "94 to 142 samples past the boundary", then
"35 to 73 past" - were thresholds crossed *long after* the event, by a craft
whose index had gone on advancing. Watching contact itself puts 06 at 1195/1196
against a boundary at 1195, 02 at 1163-1167 against 1159, 09 at 963-964 against
963. **On the nose.**

09 has no jump - it descends smoothly at about 1.4 units per 1.5-unit sample,
which is a 43-degree dive - and it comes off just as reliably. What it shares
with 06 is the other half: through the dive the collision floor is **up to 26
units below the line**, `Floor` at 4.8 ride heights where a healthy stretch reads
0.5, recovering over sixty samples.

So the shape of it: **the authored spline runs above the track surface through a
steep descent, and a craft cannot be pulled down as fast as the line falls
away.** It separates at the top of the drop, glides, and by the time it has sunk
to where the surface was, it has flown past the end of it. The path boundary
matters where there is one because a 12-unit step is a drop the craft meets in a
single sample.

#### The reconstruction is right, and the craft does pitch

Two candidates were open: a spline that genuinely leaves its track, or sample
positions reconstructed wrongly on steep ground. **The second is dead.** `down`
is a unit vector everywhere (0.9905 to 1.0000 across all twelve circuits) and
`Sample::pos - HOVER_LIFT * down` lands *exactly* on the collision surface -
median 0.0, ninetieth percentile 0.4 or better, on every circuit. The
reconstruction is correct. It is the top one per cent of samples that stand 20
to 50 units clear, and 04's worst is 0.2 against 14's 50.5.

**Nor is the craft flying level off a slope.** Its nose tracks the surface
closely while it has contact - on 09, track diving `+0.387` against a nose at
`+0.381`. What it cannot do is keep up with a dive that *steepens*: over ten
samples 09 goes `+0.387` to `+0.514` while the nose reaches only `+0.426`, and
the craft leaves at the point the gap opens.

And **04_Track does exactly the same thing and is fine.** It lifts off on its own
dive - `grounded` 1.00 to 0.50 to 0.00 over twenty samples, nose lagging the
slope the whole way - and lands, because the surface stays under it. So going
airborne on a dive is normal. Failing to come back is the bug.

#### It is not how fast the craft arrives

The obvious AI-side fix - slow into the dive so the pitch response keeps up - is
ruled out by measurement. The same benchmark at all four difficulties:

| difficulty | clean | round | respawns | 09 | 02 | 01 | 06 | 14 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Novice | 5 | 11 | 254 | 5 | 5 | 6 | 4 | 4 |
| Skilled | 7 | 11 | 30 | 5 | 6 | 7 | 6 | 5 |
| Elite | 6 | 12 | 40 | 6 | 7 | 8 | 6 | 5 |
| Ace | 6 | 11 | 41 | 6 | 7 | 8 | 6 | 6 |

**A novice falls off the same places just as often as an ace**, at a fraction of
the speed. Nothing a driver does with the throttle reaches this.

The novice total hides the other half of the same coin: **226 of those 254
respawns are 13_Track**, the circuit with the authored jump. A slow craft does
not clear it, falls in, is recovered, and does it again. So the geometry demands
a *minimum* speed in one place and is indifferent to speed in the others.

#### The player falls off too, which settles it

**Reported from a hand-driven lap of Vertica (`06_Track`) on 2026-08-12, and it
is the single most important fact on this page.** A human at the controls falls
through the same drop:

```
tick  1920  grounded 1.0  height   3.94  at [-308.8,  20.8, 184.4]
tick  1980  grounded 0.0  height  14.07  at [-288.7,   8.1, 306.5]
tick  2040  grounded 0.0  height -57.18  at [-248.9, -58.4, 409.4]
```

Nearest line index at those three positions: 1146, **1230**, 1306. The AI loses
contact at 1195-1230. **Same drop, same place, no AI involved.** Every
opponent-side reading on this page was downstream of this.

The three casts say what happens. At 1920 the floor is 4.0 under the craft -
normal. At 1980 it is **14.0 under the craft**, and the probes reach
`ride_height`, which is **5.5**. The surface is still there; the craft simply
cannot see it. `grounded` goes to zero, and with it the spring, the damper and
`DOWNFORCE_SCALE`, all of which are gated on it. By 2040 there is nothing under
the craft at all: it has flown beyond the geometry while falling.

Under the *line* the cast reads `Floor at 8.5` at all three indices - the
healthy value. The track is fine. The craft is off it.

So the mechanism, exactly: **a step down bigger than the probe reach takes the
surface out of view in a single tick, and once the craft is airborne it travels
forward faster than gravity brings it down.** At 125 units/s a craft covers 2.1
units a tick, so any surface falling away faster than 5.5 units per 2.1 of
travel - about 69 degrees - is lost outright, and 06 adds a 12.4-unit spline
step on top of a 66-degree ramp.

That is a hair's breadth from what an instantaneous downward ray can do, and it
is what "collision detection missing" means here: the probe is a point ray at
one instant, not a sweep from where the craft was to where it is.

#### What is left, and what an alternative would have to do

The remaining question is genuinely a reverse-engineering one: **what holds the
original's craft onto a steepening dive**, given ours is faithful to a force law
scored at confidence 91 in which the suspension is compression-only, the probes
reach exactly `ride_height`, and `DOWNFORCE_SCALE` scales by `grounded` - so an
airborne craft has no downforce at all, by construction and on purpose.

Worth stating because it is the tempting fix and it is the wrong one: nothing
here should be solved by pulling a craft down onto the spline. The craft *should*
fly off a crest; that is what the model is for, and 04 demonstrates it working.
An alternative has to make the craft **reconnect**, not stop it leaving - and the
measurement says reconnection fails because on those stretches there is no
surface within a probe reach for fifty to a hundred and thirty samples, not
because the craft is in the air.

What is settled either way: **tuning the driver cannot fix this**, and a grip
figure fitted against it would be fitted against whatever this turns out to be.

#### One of the five went away, and not from the AI

Reading `Antigrav::rebound_jump_time` - parsed since the handling loader landed
and never read by the force law - took **Basilico (01_Track) from eight
respawns and no clean lap to three and a 36.9s one**, and clean circuits from
six to seven. 09 dropped from six respawns to five and 05 from two to one.

The parameter arms the `landing_rebound` response, and it arms it *in the air*:
`Ship_UpdateCraft` (`0x08849df0`) keeps an airborne clock and
`Ship_HoverTwoPoint` zeroes the landing clock only once that clock has passed
the parameter, so a hop shorter than it lands on the ordinary `rebound`. This
crate had been resetting on every touchdown edge, which meant a craft flickering
in and out of contact was under `landing_rebound` almost permanently. On a
circuit whose losses were marginal that was the difference between recovering
and not. See `docs/ghidra/functions/psp-pulse-usa/engine.md`.

It changes nothing about the four that remain: those craft leave contact where
there is nothing within a probe reach to come back to, and a damping coefficient
does not reach that.

#### And then two more, from how the probes are cast at speed

`Ship_CastHoverProbes` branches at its head on `craft+0x2ec <= 50.0` - the
cached `|dot(velocity, forward)|`, recovered at 199/199 against a capture. Below
that speed it casts two independent rays. **Above it, it casts one**, and if the
front ray hits, the rear probe's entire hit record is manufactured from it: the
point translated by the world-space vector between the two probes, then pushed
along `up` by `dot(normal, forward) * 6.0` to follow the slope. The hit *flag*
is copied with it.

That last detail is the mechanism. **At speed, a front probe in contact
guarantees a rear probe in contact**, so the craft cannot shed half its
suspension because one probe overran a lip. This crate cast two independent rays
at every speed and did exactly that; the symptom is visible in a hand-driven
capture as `grounded 1.0` then `0.5` then `0.0` over two seconds.

**The guarantee is one-directional, and this paragraph used to overstate it.**
It said `grounded` "cannot read `0.5`" at speed. It can, and the original does:
all **23** of the `0.5` ticks in `data/traces/talons-junction-clean-lap.csv` are
above the threshold, with `speed_cached` - which *is* `craft+0x2ec`, the branch's
own input - between **76.4 and 111.6**. The copy only runs when the front ray
*hits*; when it misses, the fast path falls through to casting the rear for real,
which is what `oag_physics::hover::probe_pair` does and what the original is
doing on every one of those 23 ticks (front miss, rear hit). Measured by
`crates/trace/tests/hover_contact_ground_truth.rs`, which reproduces the
recording's whole `grounded` column - 2,976 of 2,976 ticks, `0.5` runs included -
by asking our probes about the original's own poses. The branch, the flag copy
and the `6.0` are unchanged; only the sentence was wrong.

Every fall on this page happens between 115 and 160 units per second, which is
to say entirely inside the branch this crate did not have.

| | before | after |
| --- | --- | --- |
| circuits managing a clean lap | 7 | **9** |
| 05 de Konstruct | never a second lap | clean 36.8s, **zero** recoveries |
| 09 The Amphiseum | no clean lap, 6 recoveries | clean 47.4s, 3 recoveries |
| 01 Basilico | 36.9s, 3 recoveries | 34.3s, 2 recoveries |
| still no clean lap | 02, 05, 09, 14, 06 | 02 Metropia, 14 Fort Gale, 06 Vertica |

All twelve circuits now complete every lap. Vertica, the circuit the whole
investigation started on, is still one of the three - its losses moved from
index 1518 to 1506 and its recoveries from six to seven, so the fast path
changed where it comes off without stopping it.

The `6.0` is transcribed and not derived: the exact slope correction over the
9-unit probe spacing would be `-9 * dot(n, forward) / dot(n, up)`, and the
original uses a flat constant. Kept literal.

#### And the last three, with a mechanism the original does not have

Metropia, Fort Gale and Vertica survived all of the above, and a hand-driven
craft still fell through two of them. Logging the vertical velocity through Fort
Gale's drop said why, and it is not something a faithful port can fix:

```
air 1   vy  -76.09 (-1.27/tick)  line dy   -8.1  below  -  above   2.0
air 2   vy  -77.24 (-1.29/tick)  line dy   -8.9  below  -  above   3.4
air 44  vy -119.01 (-1.98/tick)  line dy  -81.6  below  -  above  79.8
```

**On the first airborne tick the craft is already under the track.** Nothing
below it, and the surface two units over its head - a gap that only grows. It
rides the descent at 139 units/s, which at that gradient is **76 units/s
straight down while still in contact**; the ramp ends, and it crosses to the
underside in the single tick between one contact test and the next.

The contact test casts *down* from the hull along `-up`. Once the surface is
above the hull, no ray of any length finds it and penetration escape has no
downward hit to measure. Gravity here is about 80 units/s², so the craft is at
119 units/s down after a second and 160 after two, while the track it left
levels off overhead.

So `oag_physics::hover::sweep` asks the question the discrete test cannot: *did
the hull pass through a surface during this tick?* Each probe's motion segment,
from where it was before the integrator ran to where it is now, is cast against
the world; a crossing of a hoverable face from the front puts the craft back on
the surface with its inward velocity removed. **It is ours, not recovered**, and
it is the only mechanism in `oag-physics` that is.

It runs unconditionally, and the first attempt did not. Gating it on
`state.grounded == 0.0` looked obviously right and was exactly wrong: `grounded`
is set by `forces::evaluate` *before* the integrator moves the craft, so on the
one tick that matters it still reports the contact the craft had on the way in.
The gate skipped the only case it existed for, and the benchmark moved by one
recovery on one circuit - which is what a fix that never fires looks like.

Ungated:

| | before | after |
| --- | --- | --- |
| circuits managing a clean lap | 9 | **12** |
| circuits needing no recovery at all | 5 | **11** |
| total recoveries across the disc | 22 | **2** |

Both remaining recoveries are 01's, one of them on the standing-start lap.
Neither determinism reference moved: no probe scenario ever crosses a surface,
so the sweep never fires in one.

### What this whole thread was actually about

Five sections of this page were written chasing an AI fault that did not exist.
The opponents were fine. What was wrong was an AI line built out of a path the
lap never drives, a landing response armed on every flicker of contact, a
missing speed-gated probe path, and a contact test that could only look one way.
The AI's own tuning has not been touched since, and the twelve-circuit benchmark
went from two clean laps to twelve.

The order in which those were found is not the order they should have been
looked for in. **A player driving the same section by hand fell through it too,
and that single fact - available at any point - would have ruled out the AI on
day one.** It is worth trying before a measurement campaign, not after.

**Grip stays at 180 until the corner departures are understood.** A sweep across
all twelve circuits says 220 and 260 are quicker (38.6s and 38.4s mean clean lap
against 39.8s) and reach six clean circuits rather than five - but the respawn
count barely moves across the whole range (29 at grip 120, 35 at 180, 33 at
260). A number that does not respond to grip is not answering a grip question,
and fitting grip against it would be fitting to whatever is actually throwing
craft off those corners. `sweep_grip` is the harness; re-run it after.

### A solo lap is the benchmark

Pace should be judged on **one craft, alone**, before it is judged in traffic.
With seven craft out there every number mixes how well a craft drives with how
much the traffic cost it, and those move in *opposite* directions when
aggression changes - which is how a field measurement came to report that
raising `lateral_accel` past 180 made things worse when a solo lap says it
keeps helping (42.3s at 180, 40.7s at 220, 40.1s at 260). The field number was
measuring interference.

`solo_lap_ticks` is that benchmark and `a_solo_craft_laps_faster_at_a_harder_setting`
is its regression: on Talon's Junction a novice laps in 53.8s and an ace in
42.3s.

That single-track, single-class regression is now a board-wide one:
`crates/raceplay/tests/ai_clean_lap_gate.rs` freezes all 12 circuits x 4 speed
classes as 48 individual tests, each checking status (clean lap / no clean
lap / eliminated), clean-lap time and wall-contact ticks against a committed
baseline. It runs under `just test-data`, not `just` - see the file's own
doc comment for what a green board does and does not prove, and for why a
row can be "clean" while still grinding a wall every lap.

### Difficulty

Four levels - `novice`, `skilled`, `elite`, `ace` - chosen on the pre-race page
or as `[ai] difficulty` in `settings.toml`. It greys to N/A in the three modes
that field no opponents.

**A level degrades a competent driver; it never boosts a weak one.** The top
level is the tuning that was measured against real hulls on a real circuit, and
each level below takes something away. The other direction is the one that goes
wrong: a baseline tuned for a novice and multiplied upward has no measurement
behind its top end, so the hardest setting would be the least tested one.

**And nothing in it reads the player.** The original schedules opponent thrust
against the player's race position and the gap to them, and this page
[refuses to port that](#what-we-build-instead). A level decides how good the
opponents are before the lights, and then they race. An easy field that is easy
because it waits for you is a rigged one, and it can be felt.

Three things move, and one falls:

| | novice | skilled | elite | ace |
| --- | --- | --- | --- | --- |
| grip it believes it has | 0.30 | 0.48 | 0.70 | 1.00 |
| turn rate it may ask for | 0.60 | 0.80 | 0.95 | 1.00 |
| appetite for weapons, ramming, blocking | **0.00** | 0.45 | 0.80 | 1.00 |
| how often it misses a braking point | 1.00 | 0.50 | 0.15 | **0.00** |

The grip scale is **even in corner speed rather than in grip**, because the
target goes as the square root: those four are 0.55, 0.69, 0.84 and 1.00 of the
measured corner speed. Novice's 0.30 is not a fraction picked for shape - it is
about 54, which is what `lateral_accel` was before it was swept, and therefore
the one point on the scale with a play report behind it.

Aggression is **zero at novice** deliberately. A slow opponent that still shoots
you in the back is not an easy race, it is an annoying one. The one exception is an Eliminator won
on kills, which cannot end otherwise
([race-modes.md](race-modes.md#a-novice-of-ours-fires-in-an-eliminator-2026-12-24)).

Mistakes are the axis `docs` previously called blocked on the expensive half.
They are not: a mistake here is holding the throttle through a braking point,
and the *recovery* needs no code at all, because the controller follows a line
and getting back to it is the thing it was already doing. `Driver::mistake` is
an integer countdown, and seed zero never errs so every exact assertion keeps
measuring the plain line-follower.

Measured on `16_Track`, a minute a run, seven craft, mean speed:

| novice | skilled | elite | ace |
| --- | --- | --- | --- |
| 93 | 109 | 119 | 120 |

Nothing wrecked at any level. **`elite` and `ace` are within one per cent**,
which says the ceiling is no longer the tuning: at that point the field is at
full throttle 84 per cent of the time and what is left on the table is
elsewhere - the field takes only about 30 per cent of the track's speed
pads, which looked like the next thing worth fixing. **It was not** - see
[pads](#pads-built-measured-removed) below.

#### Mistakes are never into a tight corner (2026-11-03, `pure-ai-measured-laws`)

`Driver::blunder` does not roll within `TIGHT_REACH` (200 units) of a sample the speed plan
passed a wall closely (`SpeedPlan::tight_within`). These are the corners `plan_slack` already
holds to the plan's line, because there the line is the only one known to fit at the plan's
speed. A missed braking point there has no recovery short of the wall. Ace (mistake rate `0`)
and seed `0` are unchanged by construction: Pure Ace's eight races are byte-identical with
the rule. Novice, Skilled and Elite move on every title with a plan.

**Why: Wipeout Pure's speed pair.** Pure's engine does not double and its grounded drag is
half Pulse's, both measured ([pure-physics.md](../physics/pure-physics.md#the-noise-bar)).
On it the Novice field hit the walls far more than with the pair undone. The noise bar
(twelve airborne pitch torques, eight seeds, `opponent_autopilot_sweep::races_others`,
field alone) gave walls `562 -> 752` (median, `k = 10`) and end-of-run shield
`90.8 -> 88.6` (`k = 8`). An ablation set one Novice knob to Ace's value at a time, on four
torques. Walls, mean of four, speed pair undone against on:

| Knob at Ace's value | Pair undone | Pair on |
| --- | ---: | ---: |
| none | `580` | `760` |
| `grip_believed` | `1388` | `2042` |
| `turn_allowed` | `560` | `695` |
| `reaction_ticks` | `610` | `695` |
| `pace_share` | `1280` | `1507` |
| `mistakes` (none) | `429` | `321` |

Only removing mistakes removes the gap. An instrumented run (eight seeds, unperturbed) then
showed:

- The mistake count is the same: `1721` with the pair undone, `1751` with it on.
- A Pure mistake gains less speed (`4.3` against `9.4` u/s over its 30 ticks), but costs more.
- Walls in the 150 ticks after a mistake ends: `325` with the pair undone, `482` with it on.
  Walls with another craft within 12 units barely move (`121` against `149`).
- The brake is saturated on `33,067` ticks of those windows with the pair undone and
  `40,562` with it on: the craft cannot shed the overshoot in time.

Shorter mistakes (15 or 20 ticks) or coasting through them lowered both states about
equally and left most of the gap. Skipping the roll near a tight corner closed most of it:
on four torques the gap went from `180` walls to `52`.

**Measured with the rule** (twelve torques, eight seeds, Pure Novice, field alone):

| Comparison | Walls, median | End-of-run shield | Per-lap shield | Lap | Sweep A (ours) / B (the original's driver) |
| --- | --- | --- | --- | --- | --- |
| Pair undone, no rule -> pair on, rule | `562 -> 598` (p `0.41`, `k = 2`) | `90.8 -> 89.2` (p `0.053`, `k = 5`) | `92.5 -> 90.9` (p `0.042`, `k = 5`) | `49.8 -> 55.2` s (the acceleration) | `54 -> 52.5` (p `0.77`) / `16.5 -> 40` (p `< 0.001`, `k = 5`) |
| Pair on: no rule -> rule | `752 -> 598` (better) | `88.6 -> 89.2` | `90.8 -> 90.9` | `54.1 -> 55.2` s (p `0.019`, `k = 3`) | `74 -> 52.5` / `65.5 -> 40` |
| Residual: pair undone -> on, both with the rule | `520 -> 598` (p `0.067`, `k = 4`) | `90.0 -> 89.2` | `91.9 -> 90.9` | `50.4 -> 55.2` s | `48 -> 52.5` (p `0.5`) / `15.5 -> 40` (p `< 0.001`, `k = 8`) |

Unperturbed, eight seeds: walls `678 -> 508`, end-of-run shield `88.9 -> 90.8`, per-lap
shield `91.8 -> 92.6`, no wreck either way. None of our driver's metrics is past the
`P < 0.01` hold line against the pair-undone base, apart from the lap. The lap is the measured
half acceleration, and the rule's own `+1.1` s is p `0.019`. Sweep B is past it: those are
stints flown by the original's driver (`oag_ai::original`), which this engine does not tune,
so its rise is the speed pair acting on that driver. Against the pair-on base the rule
lowers B too (`65.5 -> 40`).

**On Pulse the rule makes Novice cleaner and a little slower.** Measured on four torques
(`0`, `1e-5`, `-1e-4`, `3e-4`), four seeds on each of the twelve circuits, so 48 races a
sample (`opponent_autopilot_sweep::races_pulse`, field alone):

| Metric | Before (four samples) | With the rule |
| --- | --- | --- |
| Race walls | `70945`-`76938` | `59076`-`66275` (every sample below every base sample) |
| Respawns | `7`-`68` | `8`-`54` |
| Wrecks | `0`-`2` | `0`-`1` |
| Per-lap shield | `77.5`-`78.7` | `78.8`-`80.5` |
| End-of-run shield | `67.1`-`68.1` | `69.4`-`71.7` |
| Lap | `50.05`-`50.54` s | `50.41`-`50.83` s |

The Pulse lone-craft gate (`race_ground_truth`) printed byte-identical output before and
after: twelve of twelve clean. Not measured: Skilled and Elite on any title, and every level
on HD, Omega and 2048. Their gates pass.

### Pads: built, measured, removed

The field crosses only about **30 per cent** of a real circuit's speed pads,
which looked like the largest thing left on the table once the pace tuning was
at its ceiling. So pad-seeking was built - a channel on the driver's view giving
the next pad's distance along the line and offset across it, resolved once at
the start by projecting each pad's centre onto the nearest spline sample - and
then it was **removed on the measurement**. It is written up here because the
next person to notice that statistic will have the same idea.

Four measurements, all the same direction. Against a control that does not chase
at all, on `16_Track`: at a greed of 0.2 the field took 108 pads against the
control's 105 and completed the same 22 laps; at 0.4, 105 pads and 21 laps; at
0.8, 101 pads and 19 laps. Chasing pads **earns nothing and then costs laps**.
Worse, with it on the four difficulty levels came out 94 / 91 / 103 / 114 - both
slower across the board and *out of order*, so the setting had stopped being
monotonic.

The reason is visible in the resolved offsets: **the artists put the racing line
through the pads worth having.** A pad far enough off the line to need a detour
is one the track is offering as a *choice*, and at these speeds the detour is
the worse half of it. Nothing about that is specific to this AI - it is a
property of how the circuits are authored.

Two things worth keeping from the exercise. Pads are authored **in pairs
straddling the line** (`281@13` beside `281@-1` on `16_Track`), so any future
"nearest pad" search picking by index alone can send a craft at the far one of a
pair - a longer trip for the same boost, and it can end up between the two
having taken neither. And a weapon pad is a different question from a speed pad:
what it is worth is not lap time but what the driver intends to fire, so if it
is ever tried again it should ride `trigger` rather than the difficulty. It was
tried, and a trigger-happy field collected 17 weapons against a timid field's
19 - noise, and confounded besides, since a pilot that fires more empties its
slot sooner and can pick up again.

**Weapon pads in an Eliminator are the exception, and they ship (2026-10-03).**
There a pickup is worth kills rather than lap time, and an opponent with an empty
slot waits a median 9.7 s for its next one on `16_Track`. Steering an empty-slot
craft at the next weapon pad cut the median time to five kills from 117 s to
108 s over 240 seeds. The channel is `Field::pad`, gated on the slot being empty
and the mode being Eliminator, so no other race moves. Chosen, not measured: see
[race-modes.md](race-modes.md#steering-for-weapon-pads-2026-10-03).

### Pilots you can author

**Every `.toml` file in `$XDG_CONFIG_HOME/oag/pilots/`** - usually
`~/.config/oag/pilots/` - is loaded at the start of a race, and **the filename
becomes the pilot's name**: `winston.toml` is a pilot called `winston`. There is
no list to register one in and no limit on how many are kept.
[`assets/ai/example-pilot.toml`](../../assets/ai/example-pilot.toml) is a
documented one to copy under any name. A pilot file declares its schema
(`toml-schema = { location = ".../v1/pilot.tosd", version = "1.0.0" }`, see
[TOML Schema](../formats/toml-schema.md)); one without it still loads, with a
warning naming the line to add, and the editor writes it on save.

A file named after one of the built-ins - `aggressive.toml`, `balanced.toml`,
`passive.toml`, `shy.toml` - **replaces** it rather than adding another pilot,
which is how a player retunes one of the four without editing the tree.

Each axis is a `[low, high]` range and each craft draws inside it. One number is
not offered as shorthand: a pilot whose every axis is fixed is one driver
wearing eight hulls, and making that the easy thing to write would be odd.
Anything a file leaves out comes from `balanced`.

`crates/raceplay/src/pilots.rs` owns it, and **`oag-ai` gains nothing** - the loader
lives in the composition root, which already owns `toml`, `serde` and `dirs` for
`settings.rs`. `include_str!` plus serde would put a TOML parser inside a
gameplay crate to save one indirection, which is what rule 1 of the
[workspace layout](../architecture/workspace-layout.md) exists to prevent. The
built-in four stay Rust constants.

Two deliberate departures from `settings.toml`: **unknown keys are an error**,
because a typo'd axis that silently does nothing is the exact frustration this
removes and there is no migration history to protect; and **nothing is rewritten
on load**, because these are hand-authored files with the author's own comments
in them.

**`commitment`'s ceiling is the most important number in the module.** It is the
only thing between a hand-written file and an opponent that corners faster than
the physics allows - which is not a faster driver, it is a driver in the wall,
on someone else's machine, in a race they did not author. Every axis is bounds
checked, and a reversed range is rejected outright, because a reversed span
still *draws* and lands outside the range it appears to state with nothing
complaining.

#### And the determinism problem it creates

A pilot read from the player's config directory makes race behaviour depend on a
file that **differs between machines by design**, which `Ship::handling` - the
existing unhashed tunable - does not: that comes off the disc and is the same
everywhere.

So `Driver` carries a `pilot: u32` digest and **it is hashed**. Left out, two
machines running "the same race" with different `winston.toml` files would
produce identical world hashes for different races: a gate claiming an agreement
it does not have, which is worse than no gate. In it, they visibly disagree.

Three things to accept with that:

- It is a digest of the **resolved numbers, never the name** - two files both
  called `winston` saying different things must not agree.
- Thirty-two bits cannot be inverted, so it says *these differ* and not *which
  file differs*. The composition root prints every roster entry's name and
  digest at the start of a race, and which pilot each grid slot drew, so a bug
  report carries it.
- **Adding a pilot reshuffles which one every slot draws**, because
  `pilot_for_slot` indexes into the roster. That is a *different* field, not a
  corrupted one - and the digest is what makes the difference visible instead of
  silent, which is the whole argument for the field.

The committed determinism constants stay machine-independent only while nothing
in that scenario flies a pilot. It does not, so the digest is `0` throughout,
and a tripwire in `the_run_visits_the_paths_it_claims_to_cover` asserts it -
because if an edit ever gave that scenario an opponent, the constants would
quietly start depending on `~/.config/oag/pilots/`.

### Shooting at somebody

**The fire law follows the driver** (2026-12-08,
[ADR-0110](../architecture/adr/0110-the-fire-law-follows-the-driver.md)). An
opponent the original driver flies fires its forward weapons on the original's own
law, `oag_ai::weapon_ai`, rolled on the title's `WeaponAIstats.xml` (every title
ships one: Pulse, Pure, HD, Omega and 2048) - see
[race-modes.md](race-modes.md#firing-on-the-originals-law-2026-10-03). An opponent
this project's driver flies (`--ai ours`, or any fallback to it in "Which AI
flies") fires on this project's law, `FireLaw::Ours`, which is what follows, with
its history. The original driver on a race whose `WeaponAIstats.xml` did not read
also fires on `FireLaw::Ours`: `FireLaw::Original` has no odds to roll without the
file, and the loader report says so. `RaceSim::set_fire_law` overrides either rule
for a sweep. Pinned by `field::fire_law::tests`,
`ours_weapon_use::our_driver_fires_on_our_law_where_the_odds_read` and
`fire_law_inherit_ground_truth` (all five titles: `Ours` before
`use_original_ai`, `Original` after).

| Driver | `WeaponAIstats.xml` read | Fire law |
| --- | --- | --- |
| The original's (`use_original_ai`) | yes | `FireLaw::Original` |
| The original's | no | `FireLaw::Ours` (no odds to roll) |
| This project's (`--ai ours`, any fallback) | either | `FireLaw::Ours` |

Before 2026-12-08 the law followed the file alone, so this project's driver fired
on the original's law on every disc title.

**An opponent fires as of 2026-08-11**, and the delete-this-paragraph moment is
worth marking: the firing *mechanism* was complete long before - rockets fly and
collide with craft - and what was missing was only ever a driver willing to pick
a target. So this stage is a policy, not a system.

`Driver::wants_to_fire` returns the slot it would shoot at, and five gates stand
in front of it:

1. There is a craft ahead at all.
2. It is inside `Tuning::weapon_range` **and outside `WEAPON_MIN_RANGE`**. The near
   bound is the one that is easy to miss: `projectile::blast` damages every
   craft in radius *including the firer*, so point-blank is a rocket fired at
   yourself.
3. It is inside a cone (`Tuning::weapon_cone`), as a **cosine and never an angle** - the transcendental
   is forbidden, and the caller measured the dot product already.
4. **The road between here and there is straight enough** (`Tuning::weapon_curvature`), by the same
   `max_curvature` the Turbo gate uses. A rocket round a corner is a rocket in a
   wall, and reusing that notion of "is this a straight" keeps the two decisions
   consistent instead of inventing a second one.
5. The trigger roll.

**`trigger` is a rate, not a probability**, and the arithmetic is worth stating
because the shape invites the wrong reading. It is rolled every tick, so what it
sets is the *expected delay* between a target entering the cone and a rocket
leaving: at full trigger about a fifth of a second, at a fifth of it about a
second and a half. Read as "a five per cent chance" it looks far too small; read
as a delay it is a driver taking a moment to line up.

The target slot comes back even though a Rocket is unguided and never uses it,
because the decision is the part worth testing and a guided weapon will want it.

#### The aim gates are tuning, and a held weapon may be forced

The range, cone and curvature gates are `oag_ai::Tuning` fields (`weapon_range`
200, `weapon_cone` 0.94, `weapon_curvature` 1/400), so a caller can widen them;
`Difficulty::tune` carries them through untouched. Start from the race's own
`RaceSim::ai_tuning()` and change only these three, or the difficulty ladder is
lost. The minimum range stays a constant: it keeps a Rocket's blast off the firer.

**Today's effective forward range is 120 along the track, not 200.** `field_for`
puts a rival in a driver's field only inside `Tuning::awareness_range`
(`AWARENESS_RANGE`, 120, by default) along the track either way, so the Euclidean
200 only matters where a circuit crosses itself, and a `weapon_range` past the
awareness range does nothing. Widen both together. Every other reader of the field
has a nearer cutoff of its own (caution's `CAUTION_RANGE`, traffic's 40, yielding's
`AWARENESS_RANGE` constant, `MINE_RANGE` 120, the Turbo's clearance), so none acts
on the far rival. The reflex clock does: it notices the rival from the wider range, so
when the rival comes inside those cutoffs it is already noticed and the driver reacts
with no reaction delay. That matters only below the top difficulty, where the delay is
nonzero. On the site's attract race, 10 minutes at seed 7 with `awareness_range` and
`weapon_range` at 400 and `weapon_cone` at 0.7 left each craft's share of ticks with a
rival in range and cone unchanged (5.5, 15.9 and 10.4 %), so the craft held the same
lines. The Cannon put 44 rounds in the air against 24. Pinned by
`a_widened_awareness_range_puts_a_rival_at_three_hundred_in_the_field`.

`RaceSim::set_held_weapon_fires_after(Some(ticks))` fires a forward weapon held for
`ticks` (`WeaponAi::held_ticks`, already in the state hash) on the opponent's next
decision, whatever the gates say, under `FireLaw::Ours` only: the Rocket, Missile,
Plasma, Shuriken, Repulser, LeachBeam and Quake on `opponent_decides`' `Ours` arm,
the Disruptor, and the Cannon, whose trigger is then held until the magazine is
empty. The weapon's own gates stay: a LeachBeam still needs a lock, a Quake waits
for the wave in flight, and a forced Rocket skips the minimum range. A Turbo held past the time is
**absorbed, not forced**: its gates (`TURBO_CLEARANCE`, `Driver::affords_boost`) are
what keep a boost out of a wall, so the timer frees the slot instead, paying the
table's `absorb` into the pool. Measured on the site's six-craft figure-eight (10 min,
seed 7) before this: the throttle gate never refused; slot 2's Turbo was refused 28,394
ticks by `affords_boost` and 4,961 by the clearance, slot 3's 14,637 and 18,433. Off by default
and unhashed, a constant of the load like `set_respawn_destroyed`.

Why: an attract race of three craft on a disc-less figure-eight (about 5478 units a
lap, its own weapons table, no `WeaponAIstats.xml`) spaced its craft about 1800
apart, so a rival in 20..200 and inside the cone came up on 5 to 16 % of ticks.
After one shot in the first minute each craft held a Rocket or Cannon for 445 to
575 s: a declined forward weapon is kept rather than absorbed, so the slot never
took another pad. Pinned by `tests::held_fire` in `oag-raceplay` and
`a_widened_weapon_range_lets_a_driver_shoot_a_rival_at_three_hundred` in `oag-ai`.

**Two things that would have been silent bugs.** The player's firing path passes
owner `0` because the player *is* slot 0; an opponent doing the same would put
rockets in the air owned by the player, which `projectile::step` flies straight
through the player before detonating them on whoever actually fired. And the
curvature gate cannot be validated synthetically at all - a straight fixture
always passes it, so a threshold set too tight would kill the feature on real
geometry and no test in CI would notice. That one is answered by a disc-backed
count instead: **159 rockets from six of the seven opponents over two minutes of
a real race.** The seventh is whoever is leading, which has nobody ahead to shoot
at.

#### Our fire law uses what it holds

Measured 2026-12-08.


The bar: under `FireLaw::Ours` an opponent uses every weapon it can hold
at least as well as under `FireLaw::Original`, and never sits on one it will not use.
Measured first with `crates/raceplay/tests/opponent_weapon_use_sweep.rs` (a scratch sweep:
Pulse PSP, VENOM, Single Race, the player parked, `03_Track`, `04_Track`, `07_Track` and
`16_Track`, both laws per seed), which counts per weapon kind what the field picked up,
fired, absorbed and still held at the flag, and the hits it landed:

```sh
OAG_SWEEP=1 OAG_SWEEP_SEEDS=1-80 OAG_SWEEP_OUT=<dir> OAG_REQUIRE_GAME_DATA=1 \
    cargo nextest run -p oag-raceplay --run-ignored only \
    -E 'test(/^opponent_weapon_use_sweep::/)'
```

A hit is the weapon's own craft-hit cue; a Mine, Bomb or Shuriken has none, so one that
vanishes within 30 units of a craft whose energy fell that tick counts (a raised Shield
takes no energy, so a hit it stopped is not counted). Cannon hits are rounds.

**Before** (seeds 1 to 40), three defects:

- **The Shield was never raised**: `spend_opponent_pickup`'s Shield arm ran under
  `Original` only, so under `Ours` every Shield went into the pool (549 of 549, against
  326 raised of 575).
- **A declined weapon was carried over every pad**: 116 Rockets, 82 Missiles, 33 Plasmas,
  34 LeachBeams held to the flag, and the field picked up fewer of every kind than under
  `Original`, because a full slot takes nothing from a pad.
- **On a twisty circuit the forward gate rarely opened**: the straight-road gate
  (`Tuning::weapon_curvature`) applied to a homing Missile and a road-following Quake as
  to a Rocket.

What changed, under `Ours` only:

1. **A Shield goes up against a threat** (`Driver::raises_shield`): a shot closing on the
   craft, a charge on its line (`Field::hazard`), a Quake wave rolling toward it or a beam
   fastened to it, nearer than `Tuning::shield_threat_range` (200), measured in
   `RaceSim::threat_to`. What a player sees coming, and what the incoming-fire warning shows:
   no hidden state is read. Never into a running Shield.
2. **A weapon held too long is absorbed before an armed pad** (`Driver::absorbs_stale`):
   held past `Tuning::stale_absorb_ticks` (1200, 20 s; a Turbo
   `stale_absorb_straight_ticks`, 2400, about a lap, since its gate opens about once a lap)
   with an armed weapon pad inside `Tuning::stale_absorb_reach` (150, the pad pull's
   `PAD_LOOKAHEAD`) ahead on the line (`RaceSim::armed_pad_ahead`, the search
   `RaceSim::pad_for` uses). Checked after the weapon's own arm declined that tick, so a
   Turbo on the pad's straight boosts rather than going into the pool. Never a Mine or Bomb
   mid-drop, a Cannon whose magazine has started, a mod's own pickup, or a weapon
   `set_held_weapon_fires_after` would force out instead.
3. **A forward weapon is aimed by how it flies** (`Driver::wants_to_fire_as`, `Flight`): a
   Missile and a LeachBeam (homing, a lock) skip the straight-road gate, a Quake (rolls
   along the road) the cone too. A Rocket, Plasma, Shuriken and Repulser keep every gate:
   a straight shot round a bend is a shot into a wall.

The stale time came from the sweep: at 4 s the field threw away weapons its gates would
have fired a little later (Rocket fired 344 to 241); at 20 s every kind but the Turbo met
the bar; a Turbo never absorbed held the slot and pulled six other kinds under; a Turbo
absorbed after 40 s met it with the rest. At a threat range of 80 the field raised fewer
Shields than `Original` (284 against 326).

Seeds 1 to 40, before and after (`Original`'s columns are identical in both runs):

| Kind | Original picked / fired / hits | Ours before: picked / fired / absorbed / held to end / hits | Ours after: picked / fired / absorbed / held to end / hits |
| --- | --- | --- | --- |
| Autopilot | 245 / 245 / 0 | 218 / 218 / 0 / 0 / 0 | 435 / 435 / 0 / 0 / 0 |
| Bomb | 281 / 222 / 202 | 261 / 201 / 5 / 55 / 180 | 501 / 246 / 224 / 31 / 210 |
| Cannon | 397 / 241 / 6810 | 363 / 245 / 0 / 118 / 6811 | 724 / 251 / 356 / 117 / 7069 |
| LeachBeam | 160 / 96 / 96 | 144 / 110 / 0 / 34 / 110 | 324 / 141 / 157 / 26 / 141 |
| Mine | 429 / 356 / 1036 | 402 / 350 / 0 / 52 / 939 | 749 / 396 / 315 / 38 / 1005 |
| Missile | 373 / 229 / 210 | 359 / 277 / 0 / 82 / 276 | 736 / 337 / 353 / 46 / 336 |
| Plasma | 109 / 69 / 24 | 97 / 64 / 0 / 33 / 34 | 213 / 75 / 128 / 10 / 32 |
| Quake | 96 / 56 / 204 | 84 / 65 / 0 / 19 / 221 | 174 / 105 / 56 / 13 / 262 |
| Rocket | 472 / 300 / 339 | 460 / 344 / 0 / 116 / 566 | 835 / 327 / 452 / 56 / 547 |
| Shield | 575 / 326 / 0 | 549 / 0 / 549 / 0 / 0 | 1076 / 365 / 631 / 80 / 0 |
| Turbo | 597 / 215 / 0 | 544 / 205 / 0 / 339 / 0 | 1031 / 233 / 633 / 165 / 0 |

Seeds 1 to 80, after:

| Kind | Original picked / fired / hits | Ours picked / fired / hits |
| --- | --- | --- |
| Autopilot | 484 / 484 / 0 | 891 / 891 / 0 |
| Bomb | 528 / 422 / 386 | 994 / 481 / 413 |
| Cannon | 760 / 485 / 13459 | 1415 / 526 / 14252 |
| LeachBeam | 345 / 208 / 208 | 684 / 316 / 316 |
| Mine | 846 / 684 / 1915 | 1573 / 791 / 2019 |
| Missile | 788 / 494 / 460 | 1487 / 719 / 718 |
| Plasma | 262 / 164 / 54 | 495 / 185 / 71 |
| Quake | 170 / 101 / 363 | 329 / 204 / 529 |
| Rocket | 882 / 571 / 581 | 1650 / 623 / 988 |
| Shield | 1156 / 637 / 0 | 2199 / 760 / 0 |
| Turbo | 1217 / 448 / 0 | 2107 / 487 / 0 |

Over 80 seeds `Ours` fires every kind at least as often as `Original` and lands at least
as many hits with each. Still short, and why:

- **Mine hits on seeds 1 to 40 alone** (1005 against 1036; 2019 against 1915 over 80).
  Both laws lay mines by `Driver::wants_to_drop`; the difference is the field shielding
  against a charge on its line, which this count does not see as a hit: with
  `OAG_SWEEP_SHIELD_RANGE=0` (no Shield ever raised) the same seeds land 1063.
- **Per circuit**, the straight shots and the Shield on `07_Track` (Rocket 66 against 87,
  Plasma 13 against 21, Cannon 53 against 63, Shield 71 against 91; Rocket hits 123
  against 76) and the Turbo on `03_Track` and `04_Track` (23 against 30, 21 against 26). On
  a twisty circuit the straight-road gate is what keeps a Rocket out of the wall, and the
  Turbo's gate is the crash guard behind [The Turbo gate reads the
  plan](#the-turbo-gate-reads-the-plan); neither is loosened for the count.

Pinned by `weapon_use_tests` in `oag-ai`, `tests::ours_weapon_use` and
`field::fire_law::tests::only_a_straight_shot_is_held_to_a_straight_road` in
`oag-raceplay`.

#### Lining up a shot

Measured 2026-12-09. **Ours, chosen, not measured**, no confidence
score: the original's opponents never steer to aim (`WeaponAi_FindTargetInPath`,
`0x08850edc`, only predicts whether a craft crosses the shot's path;
[weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md)).

**What is built.** Our driver holding a Rocket, a Plasma bolt or a Cannon, or with a
Plasma bolt still charging on its nose (the pickup is spent at the press and the bolt
leaves along the craft's heading a `CHARGE_SECONDS` later), pulls its finished lateral
offset 0.8 of the way toward the rival it would shoot (since 2026-12-10 the Cannon and Rocket only:
each weapon has its own values, "Per weapon" below) (`oag_ai`'s `driver/aim.rs`,
`Driver::toward_target`; the caller sets `oag_ai::Field::armed` in
`RaceSim::armed_for`). A steering input like a player's: no thrust, no motion the
physics does not make. The rival is the one `Driver::aimable` accepts for a straight
shot, and the lean is off:

- inside 40 units (a ram, not an aim) and for a rival held more than 0.6 of the room
  toward a wall (it is aimed at from inside that margin);
- while a laid charge is being dodged or a pad pulled for;
- near a wall the speed plan passed closely, within `RUN_UP_REACH` of a jump's run-up
  or over unsupported road;
- **unless the road stays straight 250 units past the rival** (`RECOVERY`), by the
  same `max_curvature_stepped` reading the fire gate uses, so the craft is back on its
  line before the next bend or crest. Without it a lean on the straight before
  `05_Track`'s dive (line index ~1100-1225) left craft off their line at the lip:
  over 48 seeds, craft holding one of the three took 91 rescues against 29 with the
  lean off; with it, 44, against 47 for the lean-off race re-run with a `1e-5`
  gravity nudge (`perturb::apply`).

`RaceSim::set_aim_steering(false)` turns it off. A person's craft (its autopilot
included) never leans.

**The lean alone bought Cannon volume on Pulse, nothing else measurable.** The sweep,
`crates/raceplay/tests/aim_steer_sweep.rs`: every craft on our driver (slot 0 flown as
an opponent), VENOM, Single Race, the same seed with the lean off and on, plus a third
arm with the lean off and the race nudged, which is what two runs of one law differ by:

```sh
OAG_SWEEP=1 OAG_SWEEP_NOISE=1 OAG_SWEEP_SEEDS=24 OAG_REQUIRE_GAME_DATA=1 \
    cargo nextest run -p oag-raceplay --run-ignored only --no-capture -j 1 aim_steer_sweep
```

The tables were measured before a charging Plasma bolt counted as armed; the handout
run below measures that. Hits are
craft hits (`*HitShip` cues), shots leave the nose (a Rocket volley is three); lap is the
field's mean; "armed" walls and rescues are the shooter's own, ticks it held one of the
three and had not just been hit. Shield is the end-of-run field mean; per-lap shield was
not measured.

| Pulse, 6 circuits x 24 seeds | off | on | off, nudged |
| --- | --- | --- | --- |
| Rocket hits / shots | 499 / 948 (0.53) | 494 / 948 (0.52) | 534 / 1005 (0.53) |
| Plasma hits / shots | 32 / 79 | 30 / 81 | 36 / 75 |
| Cannon hits / rounds | 8691 / 10926 (0.80) | 9210 / 11402 (0.81) | 8765 / 10915 (0.80) |
| Mean lap | 40.903 s | 40.957 s | 40.939 s |
| Walls, rescues | 26333, 96 | 27242, 113 | 27848, 187 |
| Armed walls, rescues | 1796, 23 | 2133, 39 | 2546, 43 |
| End-of-run shield | 60.5 | 59.6 | 59.3 |

| HD, Talon's Junction and Ubermall x 24 seeds | off | on | off, nudged |
| --- | --- | --- | --- |
| Rocket hits / shots | 213 / 321 (0.66) | 242 / 345 (0.70) | 246 / 378 (0.65) |
| Plasma hits / shots | 16 / 33 | 21 / 34 | 15 / 36 |
| Cannon hits / rounds | 2632 / 3092 (0.85) | 2553 / 2992 (0.85) | 2669 / 3089 (0.86) |
| Mean lap | 42.395 s | 42.424 s | 42.395 s |
| Walls, rescues | 5430, 0 | 5843, 0 | 5434, 1 |

Pulse circuits `01`, `02`, `03`, `05`, `10`, `16`. The Cannon's extra hits on Pulse are
extra rounds (`Driver::holds_fire` keeps the trigger down while the target stays in the
gates, and the lean keeps it there), not better aim: hits per round are unchanged. Seed
by seed the totals are weak: on Pulse the lean lands more Cannon hits than off in 53
seeds and fewer in 45 (the nudged arm, 70 and 69), and the field's lap is slower in 68
and faster in 51 (nudged, 73 and 71). Everything else sits inside what the nudge alone
moves.

**Why: the lean is almost never on.** With a Plasma handed to every empty slot every two
seconds (`OAG_SWEEP_HAND=plasma`, about 1,500 bolts a Pulse arm), hits per bolt are 0.42
off and 0.43 on (nudged 0.44), and at release the nearest craft ahead in the cone sits
within 2 units of the nose in 38 % of releases either way (`16_Track`, 8 seeds: 101 of
266 off, 92 of 245 on). Counting the gates over two such races, the lean ran on 1.5 % of
armed ticks (1,130 of about 76,000), and on 682 of those the rival was already within
2 units. What keeps it off: nobody noticed ahead (24,541), a rival inside 40 units
(9,192), no straight road to the rival (about 3,000), outside the cone (1,430). Widening
it to 25 units and a 0.85 cone moved neither number (2 %; 102 of 257 lined up).

Tried and dropped: holding a Rocket or Plasma's trigger until the rival is within 2 units
of the nose while leaning: Pulse Rocket hits per shot 0.53 with it and without.

##### Leading the target

Measured 2026-12-09, same provenance (ours, chosen, not measured).

**Where the shot goes at release.** Following every Rocket and Plasma bolt from its
release (`OAG_SWEEP_DIAG`, Rocket and Plasma handed out, 6 seeds a Pulse circuit) against
the nearest craft ahead in the cone: a straight shot gains only 40 to 55 units a second
on that craft (it leaves at about the firer's own speed and a little more), so it is about
a second in flight, and the rival drifts across the nose at a median 7 to 8 units a
second, its offset at release a median 3. Scoring a shot that ended within 11 units of its
target as close (a proxy; the cue carries no victim), a Rocket released with the rival
within 1.5 units of the nose came close 56 % of the time and one 6 to 12 off 34 %; by the
**predicted** miss, offset plus drift times the flight, under 3 units 73 %, over 12
units 21 %. The drift, not the offset, decides.

**What is built.** `oag_ai::Rival::drift` (the rival's velocity across the nose, relative
to the firer) and `oag_ai::Field::armed` as an `oag_ai::Shot`: the shot's gain on its craft
along the nose, from each launcher's own law and the disc's weapon table (Rocket class
speed and release scale, Plasma launch speed on the craft's, Cannon `500` km/h on the
craft's), and its delay, a Plasma bolt's charge left (`CHARGE_SECONDS` at the press: the
original hard-codes the second and never reads the table's `charge_time`). Then:

- the lean aims at where the rival will be when the shot arrives (`led_miss`: offset plus
  drift times delay and flight, no lead past 2 s of flight);
- a Rocket's trigger and a Cannon's held trigger wait until that predicted miss is inside
  4 units (`Driver::leads`, the sixth gate of `wants_to_fire_as`, and `holds_fire`), for at
  most 3 s of holding the pickup (`WeaponAim::patience`), then go back to the plain gates;
- a Plasma press is not held: drift does not hold over a charge and a flight, and gating
  the press on it left most bolts unused (Pulse Plasma hits 32 to 9, unused 29 to 81);
  the lean lines the release up through the charge instead;
- none of it while the original's driver flies the opponents: its craft firing on our
  law (no odds table) keep that trigger without the lead (`RaceSim::armed_for`).

| Pulse, 6 circuits x 24 seeds | off | on (lean, lead) | off, nudged |
| --- | --- | --- | --- |
| Rocket hits / shots | 499 / 948 (0.53) | 538 / 912 (0.59) | 534 / 1005 (0.53) |
| Plasma hits / shots | 32 / 79 (0.41) | 34 / 83 (0.41) | 36 / 75 (0.48) |
| Cannon hits / rounds | 8691 / 10926 (0.80) | 8784 / 10401 (0.84) | 8765 / 10915 (0.80) |
| Rocket, Plasma, Cannon unused at the end | 167, 29, 109 | 171, 27, 116 | 163, 31, 111 |
| Mean lap | 40.903 s | 40.873 s | 40.939 s |
| Walls, rescues | 26333, 96 | 25720, 150 | 27848, 187 |
| Armed walls, rescues | 1796, 23 | 2622, 38 | 2546, 43 |
| End-of-run shield | 60.5 | 60.2 | 59.3 |

| HD, Talon's Junction and Ubermall x 24 seeds | off | on (lean, lead) | off, nudged |
| --- | --- | --- | --- |
| Rocket hits / shots | 213 / 321 (0.66) | 215 / 324 (0.66) | 246 / 378 (0.65) |
| Plasma hits / shots | 16 / 33 (0.48) | 20 / 37 (0.54) | 15 / 36 (0.42) |
| Cannon hits / rounds | 2632 / 3092 (0.85) | 2743 / 3066 (0.89) | 2669 / 3089 (0.86) |
| Mean lap | 42.395 s | 42.416 s | 42.395 s |
| Walls, rescues | 5430, 0 | 5241, 0 | 5434, 1 |
| Armed walls | 543 | 615 | 513 |
| End-of-run shield | 61.8 | 60.5 | 58.8 |

**Read.** Accuracy rises past the nudge for the Pulse Rocket (0.53 to 0.59) and the
Cannon on both titles (0.80 to 0.84, 0.85 to 0.89); the HD Rocket does not move. Hit
totals, lap, walls, rescues and shield all move less than the nudge does or than about
two of their own per-seed standard deviations (on minus off, seed by seed, summed:
Pulse rescues `+54`, sd 32, nudge `+91`; HD armed walls `+72`, sd 92).

**Patience is the trade.** Without a patience the trigger waited for a lead
indefinitely: Rocket hits per shot 0.75 on Pulse and 0.79 on HD, Cannon 0.93 and 0.98,
but a Rocket held for a lead that never came was carried to the end (Pulse unused 167 to
236), total Rocket hits did not rise, and the held pickup blocked the next one (a mod's
slipstream was never picked up and used in
`slipstream_energy_turbo_ground_truth`). Three seconds gives most of the pickups back and
keeps part of the gain; each weapon now carries its own ("Per weapon", below).

**The Plasma does not gain.** With one handed to every empty slot every two seconds
(`OAG_SWEEP_HAND=plasma`, 8 seeds a circuit, before the patience) hits per bolt are 0.42
off, 0.42 on and 0.44 nudged on Pulse (1,541, 1,567 and 1,472 bolts) and 0.56, 0.55 and
0.54 on HD: leaning through the charge does not line the release up. Why, and the
Plasma's values, in "Per weapon" below.

Reproduce with the command above; `OAG_SWEEP_DIAG=1` prints one `SHOT` line per Rocket or
Plasma release.

##### Per weapon

Measured 2026-12-10, same provenance (ours, chosen, not measured; no
confidence score).

**What is built.** Every value of the lean and the lead is the held weapon's own:
`oag_ai::Tuning::aim` holds an `oag_ai::WeaponAim` for the Rocket, the Plasma and the
Cannon, and `oag_ai::Shot` names its weapon (`oag_ai::Unguided`) and whether its trigger is
already pulled (a Plasma bolt charging), set by `RaceSim::armed_for`. Per weapon: `pull`
(zero turns that weapon's lean off), `min_range`, `max_range` (`None` leans as far as
`Tuning::weapon_range` shoots), `lead` (the share of the rival's drift predicted),
`max_flight`, `lead_miss`, `patience`, and the lean's timing: `lean_after` (seconds held
before it starts) and `let_go` (seconds of a pressed shot's delay left at which it stops).
The charge and each shot's speed stay the disc's (`Shot::delay`, `Shot::gain`). Shared:
`RECOVERY`, `MARGIN` and `MIN_GAIN` in `aim.rs`, and `Tuning::awareness_range`. A Plasma
press stays ungated as its patience of zero. With the values below all equal to the earlier
shared ones, 36 races (Pulse and HD, every weapon, a Plasma handout with `OAG_SWEEP_DIAG`)
printed byte-identical results before and after the split.

| Weapon | pull | lead | lead_miss | patience | other values |
| --- | --- | --- | --- | --- | --- |
| Rocket | 0.8 | 1 | 4 | 3 s | 40, `None`, 2 s, 0, 0 |
| Plasma | **0** | **0** | 4 | 0 | the same |
| Cannon | 0.8 | 1 | 4 | 3 s | the same |

Other values: `min_range`, `max_range`, `max_flight`, `lean_after`, `let_go`.

**The sweep.** `crates/raceplay/tests/aim_steer_sweep.rs` with named arms
(`OAG_SWEEP_ARMS`, each `label:spec`, the spec `off`, `on` or per-weapon values, `+eps` for
the nudged race), natural races, every craft on our driver, VENOM, Single Race, Pulse
circuits `01`, `02`, `03`, `05`, `10`, `16` x 48 seeds (288 races an arm), HD Talon's
Junction and Ubermall x 48 seeds (96 races an arm):

```sh
OAG_SWEEP=1 OAG_SWEEP_SEEDS=48 OAG_REQUIRE_GAME_DATA=1 \
OAG_SWEEP_ARMS='off:off;on:on;on+eps:on+eps;nopull:rocket.pull=0;p1m2:rocket.patience=1,rocket.lead_miss=2' \
    cargo nextest run -p oag-raceplay --cargo-profile release --run-ignored only \
    --no-capture -j 1 aim_steer_sweep_pulse
```

`on` is the earlier shared values (pull 0.8, patience 3 s, miss 4 for all three).
"d hits" is the sum over races of the arm's hits minus `on`'s in the same race, with the
standard deviation of that sum; the nudged arm `on+eps` is `on` again with a `1e-5`
gravity nudge, so its own d is what two runs of one law differ by. An effect counts only
past both two of its sds and the nudged arm's d. Hits are craft hits (`*HitShip` cues),
unused are pickups that left the slot without a shot, held are those still in it at the
end; shield is the end-of-run field mean (per lap not measured).

| Rocket, seeds 0-47 | Pulse hits / shots | d hits (sd) | unused, held | HD hits / shots | d hits (sd) |
| --- | --- | --- | --- | --- | --- |
| off (no lean, no lead) | 1081 / 2166 (0.50) | -90 (43) | 370, 104 | 458 / 723 (0.63) | -3 (27) |
| on (0.8, 3 s, 4) | 1171 / 2088 (0.56) | 0 | 356, 147 | 461 / 726 (0.63) | 0 |
| on, nudged | 1183 / 2151 (0.55) | +12 (49) | 350, 123 | 517 / 756 (0.68) | +56 (23) |
| patience 0 (no lead) | 1119 / 2166 (0.52) | -52 (30) | 349, 127 | 483 / 753 (0.64) | +22 (18) |
| pull 0 | 1155 / 2070 (0.56) | -16 (27) | 372, 139 | 469 / 726 (0.65) | +8 (18) |
| 1 s, miss 2 / 4 / 8 | 0.52 / 0.51 / 0.51 | -47 / -80 / -77 | 345-354, 130-140 | 0.65 / 0.64 / 0.65 | +32 / +34 / +34 |
| 3 s, miss 2 / 8 | 0.56 / 0.54 | +27 (22) / -44 (18) | 344-367, 151-159 | 0.65 / 0.65 | +7 / +38 |
| 6 s, miss 2 / 4 / 8 | 0.56 / 0.57 / 0.56 | -33 / -26 / -62 | 384-388, 150-158 | 0.67 / 0.65 / 0.66 | +12 / +7 / +49 |

| Cannon, seeds 0-47 | Pulse hits / rounds | d hits (sd) | HD hits / rounds | d hits (sd) |
| --- | --- | --- | --- | --- |
| off | 14631 / 18394 (0.80) | -800 (496) | 4579 / 5343 (0.86) | -344 (285) |
| on (0.8, 3 s, 4) | 15431 / 18294 (0.84) | 0 | 4923 / 5539 (0.89) | 0 |
| on, nudged | 15376 / 18043 (0.85) | -55 (536) | 4909 / 5515 (0.89) | -14 (290) |
| patience 0 | 15266 / 18767 (0.81) | -165 (378) | 4801 / 5567 (0.86) | -122 (204) |
| pull 0 | 14753 / 17832 (0.83) | -678 (265) | 4592 / 5390 (0.85) | -331 (181) |
| 1 s, miss 2 / 4 / 8 | 0.82 / 0.82 / 0.83 | -176 / -427 / +23 | 0.87 / 0.87 / 0.87 | -221 / -133 / -142 |
| 3 s, miss 2 / 8 | 0.83 / 0.83 | -460 / +401 | 0.88 / 0.87 | -125 / -159 |
| 6 s, miss 2 / 4 / 8 | 0.85 / 0.87 / 0.85 | -478 / +442 (327) / +310 | 0.87 / 0.90 / 0.87 | -652 / -36 (177) / -64 |

Lap (40.80 to 40.89 s on Pulse, 42.34 to 42.39 s on HD), rescues and end-of-run shield
(61.1 to 62.7, 60.5 to 63.2) moved no more between arms than the nudge moves them. Cannon
unused 205 to 234 and held 175 to 203 on Pulse in every arm.

**The Plasma.** At every press (a bolt starting its charge, `PRESS` lines under
`OAG_SWEEP_DIAG`, a Plasma handed to every empty slot every two seconds, 8 seeds a Pulse
circuit and 16 an HD one), the craft nearest ahead in the cone, its offset across the
nose and its drift relative to the firer, then that craft's offset across the firer's
release heading at the tick the bolt came nearest to it: how well a lead of share `s`,
offset plus `s` times drift times the true press-to-arrival time, predicts it. The true
time is something the driver does not have, so the lead's showing is its best case. Presses
whose bolt was gone on its first tick of flight (no arrival) are left out.

| Lead share | Pulse, 1,437 presses: median miss of the prediction | within 4 units | HD, 793 presses | within 4 |
| --- | --- | --- | --- | --- |
| 0 (where it is now) | 6.6 | 36 % | 9.4 | 26 % |
| 0.25 | 7.6 | 33 % | 9.7 | 25 % |
| 0.5 | 9.3 | 28 % | 10.7 | 20 % |
| 1 (the full lead) | 13.1 | 19 % | 14.8 | 12 % |

Median 1.4 s from press to arrival, median drift 6.4 (Pulse) and 8.0 (HD) units a second:
**no prediction over the charge and the flight beats none.** The lean itself does not
gain either, whatever it aims at or when it lets go (the same handout, 48 Pulse and 32 HD
races an arm; d against `on`): off 0.42 (-10, sd 17) and 0.57 (+19, 12), on 0.42 and 0.55,
nudged 0.42 (+25, 18) and 0.54 (+4, 11), pull 0 0.42 (-10) and 0.55 (+18), lead 0 0.43
(+8) and 0.51 (+10), `let_go` 0.5 s 0.43 (+3) and 0.55 (+3). So the Plasma neither leans
nor leads.

**Read, and the choice.**

- **Rocket: the lead is the gain, the lean is not.** No lead (patience 0) costs 52 hits
  on Pulse, about two sds, and off costs 90; pull 0 with the lead kept ties (-16, sd 27;
  HD +8, sd 18). A patience of 1 s gives back up to 80 hits on Pulse; 6 s and a 2 or 8
  unit miss land inside the nudge on both titles. So patience 3 s, miss 4, and the pull
  stays 0.8: 0 and 0.8 tie on hits, and pull 0 moved two Omega ground-truth races (a
  false `Beneath` rescue on Arena Phantom's deck road at line index ~4713, which the
  craft drives through with the rescue off, and Sol Elite's survivors from 6 to 5 with
  the Plasma's change), so the value with the smaller change to every race wins.
- **Cannon: the lean is the gain.** Pull 0 costs 678 rounds hit on Pulse (2.6 sds) and 331
  on HD (1.8). 6 s with a miss of 4 led the Pulse grid (+442, 0.87 a round) and lost on HD
  (-36), the twelve arms against one base being where a winner by chance shows; the 3 s
  and 4 it had stay.
- **Plasma:** pull 0, lead 0, as above.

**Confirmation on fresh seeds** (48-95, `OAG_SWEEP_FIRST_SEED=48`; `cand` is the chosen
defaults, `rpull0` the Rocket's pull 0 alone):

`cand` here is the Rocket's pull 0 with the Plasma's pull 0; the shipped defaults are
`on` with the Plasma's pull and lead 0 (Rocket and Cannon as `on`).

| Seeds 48-95 | Pulse Rocket | d (sd) | Pulse Cannon | d (sd) | HD Rocket | d (sd) | HD Cannon | d (sd) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| off | 874 / 1824 (0.48) | -89 (39) | 15538 / 19091 (0.81) | +428 (406) | 352 / 546 (0.64) | -90 (24) | 4980 / 5712 (0.87) | +17 (268) |
| on | 963 / 1803 (0.53) | 0 | 15110 / 17693 (0.85) | 0 | 442 / 615 (0.72) | 0 | 4963 / 5570 (0.89) | 0 |
| on, nudged | 867 / 1737 (0.50) | -96 (45) | 15023 / 17702 (0.85) | -87 (489) | 401 / 588 (0.68) | -41 (27) | 5035 / 5628 (0.89) | +72 (221) |
| cand | 952 / 1800 (0.53) | -11 (29) | 15356 / 17947 (0.86) | +246 (257) | 421 / 612 (0.69) | -21 (16) | 4990 / 5649 (0.88) | +27 (123) |
| cand, nudged | 860 / 1701 (0.51) | -103 (46) | 15476 / 18096 (0.86) | +366 (480) | 382 / 573 (0.67) | -60 (25) | 4976 / 5635 (0.88) | +13 (244) |
| rpull0 | 939 / 1791 (0.52) | -24 (27) | 15212 / 17902 (0.85) | +102 (232) | 424 / 627 (0.68) | -18 (15) | 4874 / 5537 (0.88) | -89 (120) |

Both candidates tie the shared values on every weapon and title (Plasma, natural races:
105 / 245 against 111 / 248 on Pulse, 27 / 45 against 29 / 44 on HD). Total hits do not
rise against the shared values; what rose, against no lean and no lead at all, is the
Rocket's lead on Pulse (+90 on seeds 0-47, +89 on 48-95, each above two sds and the nudge)
and HD's Rocket on the fresh seeds only (+90, sd 24, against +3 on 0-47). The Cannon's
total against off flips sign between the seed sets (-800, +428): its per-round rate (0.80
to 0.84, 0.81 to 0.85; HD 0.86 to 0.89, 0.87 to 0.89) is what replicates. Rocket and
Plasma unused and held at the end are inside the nudge in every arm. Running the
Rocket-pull-0 default as an arm reproduced `cand`'s 288 Pulse races exactly.

##### Aim by difficulty

Measured 2026-12-10, same provenance (ours; the factors are **chosen, not measured**, no
confidence score).

**What is built.** `oag_ai::Difficulty::tune` scales each weapon's measured `WeaponAim`
(`Difficulty::aim`): `lead`, `pull` and `patience` by the level's shares and `lead_miss` by its
widening factor (`Difficulty::aim_skill`); every other aim value stays the measured one.
`Elite` (the default) and `Ace` return the measured aim untouched (no multiply), so a default or
Ace field aims bit for bit as before, and the test `the_top_levels_aim_exactly_as_measured`
holds it. `Difficulty::tune_at_scale` (a campaign cell's skill scale) blends the same four values
between its two neighbouring levels, so a cell between Medium and Hard moved with Skilled.
No aim error is drawn from the seeded `Rng`: a new draw would shift every level's stream,
Ace's included.

| Level | lead share | pull share | patience share | `lead_miss` factor |
| --- | --- | --- | --- | --- |
| Novice | 0 | 0 | 0 (never waits) | 1 (not read at Novice itself) |
| Skilled | 0.35 | 0.4 | 0.5 (1.5 s) | 2 (8 units) |
| Elite | 1 | 1 | 1 (3 s) | 1 (4 units) |
| Ace | 1 | 1 | 1 | 1 |

Elite at 0.7 lead and pull was built first and was set back to the measured aim: the sweep
could not tell it from Ace, while it moved three default races' outcomes past their thresholds
(`eliminator_pads_ground_truth`'s steering-for-pads ratio 1.17 against 1.2,
`projectile_tilt_ground_truth`'s HD Shuriken tilted 20.6 degrees, and 2048 Sol at Elite with a
craft respawned 20 times and no flying lap; all green at 1.0). Those three are fragile
race-outcome thresholds that a changed race path trips.

The rows are the same for the Rocket, the Plasma and the Cannon (`aim_skill` takes the
weapon, so one can get its own row); the Plasma's measured `pull`, `lead` and `patience` are
zero, so no level of it leans, leads or waits. A Novice fires nothing
(`Difficulty::aggression` is zero) outside an Eliminator
([race-modes.md](race-modes.md#a-novice-of-ours-fires-in-an-eliminator-2026-12-24)),
and there it neither leans nor leads. A mod's
`[ai-aim]` (`docs/tools/mods.md`, "AI aim") replaces the measured values each level is scaled
from.

**The ladder.** `aim_steer_sweep` with the field at Ace (`OAG_SWEEP_DIFFICULTY=ace`) and
only the aim swapped per arm (`aim=<level>`), so the driver's other skills are equal in every
arm. Natural races, every craft on our driver, VENOM, Single Race, Pulse circuits `01`, `02`,
`03`, `05`, `10`, `16`, 288 races a seed set. `skilled B` is a second share set tried beside
the shipped one (patience 1 s, miss 12, both weapons). d is the arm minus Ace in the same
races, with its standard deviation: "d hits" sums the per-race differences, "d rate" is hits
per shot, its sd by bootstrap over races. `ace+eps` is Ace with the `1e-5` nudge.

```sh
OAG_SWEEP=1 OAG_SWEEP_SEEDS=48 OAG_REQUIRE_GAME_DATA=1 OAG_SWEEP_DIFFICULTY=ace \
OAG_SWEEP_ARMS='novice:aim=novice;skilled:aim=skilled;skilledb:aim=skilled,rocket.patience=1,rocket.lead_miss=12,cannon.patience=1,cannon.lead_miss=12;ace:aim=ace;ace+eps:aim=ace+eps' \
    cargo nextest run -p oag-raceplay --cargo-profile release --run-ignored only \
    --no-capture -j 1 aim_steer_sweep_pulse
```

(`OAG_SWEEP_FIRST_SEED=48` for the second set.)

| Rocket | Hits / shots (rate) | d hits (sd) | d rate (sd) |
| --- | --- | --- | --- |
| Novice, seeds 0-47 | 1045 / 2199 (0.475) | -46 (43) | -0.052 (0.016) |
| Skilled, seeds 0-47 | 1082 / 2184 (0.495) | -9 (40) | -0.032 (0.015) |
| Skilled B, seeds 0-47 | 1079 / 2187 (0.493) | -12 (38) | -0.034 (0.015) |
| Ace, seeds 0-47 | 1091 / 2070 (0.527) | 0 | 0 |
| Ace nudged, seeds 0-47 | 1108 / 2033 (0.545) | +17 (46) | +0.018 (0.017) |
| Novice, seeds 48-95 | 941 / 1869 (0.503) | -3 (42) | -0.035 (0.018) |
| Skilled, seeds 48-95 | 889 / 1812 (0.491) | -55 (39) | -0.048 (0.018) |
| Skilled B, seeds 48-95 | 908 / 1818 (0.499) | -36 (40) | -0.039 (0.018) |
| Ace, seeds 48-95 | 944 / 1752 (0.539) | 0 | 0 |
| Ace nudged, seeds 48-95 | 922 / 1720 (0.536) | -22 (42) | -0.003 (0.019) |
| Novice, both (576 races) | 1986 / 4068 (0.488) | -49 (60) | -0.044 (0.012) |
| Skilled, both | 1971 / 3996 (0.493) | -64 (56) | -0.039 (0.012) |
| Skilled B, both | 1987 / 4005 (0.496) | -48 (55) | -0.036 (0.012) |
| Ace, both | 2035 / 3822 (0.532) | 0 | 0 |
| Ace nudged, both | 2030 / 3753 (0.541) | -5 (62) | +0.008 (0.013) |

| Cannon, both (576 races) | Hits / rounds (rate) | d hits (sd) | d rate (sd) |
| --- | --- | --- | --- |
| Novice | 30248 / 36861 (0.821) | -838 (628) | -0.041 (0.007) |
| Skilled | 30886 / 36947 (0.836) | -200 (594) | -0.025 (0.006) |
| Skilled B | 30593 / 37126 (0.824) | -493 (591) | -0.037 (0.007) |
| Ace | 31086 / 36097 (0.861) | 0 | 0 |
| Ace nudged | 31021 / 36102 (0.859) | -65 (732) | -0.002 (0.007) |

Skilled against Novice, both seed sets: Rocket rate +0.005 (0.010), hits -15 (50); Cannon rate
+0.015 (0.006), hits +638 (598).

Lap (40.44 to 40.52 s) and end-of-run shield (57.8 to 59.6, per lap not measured) stay within
what the nudge moves them. Respawns of the field, seeds 0-47 and 48-95: Ace 346 and 239, Ace nudged 328 and 219, Skilled
349 and 294, Novice 299 and 257.

**Read.** In **hits** the ladder does not separate: Skilled's Rocket lands 1971 against Novice's
1986 and Ace's 2035 (Skilled minus Ace -64, sd 56). A driver that waits less shoots more often
and less accurately, and lands about as many. **Per shot**, Skilled sits below Ace past two sds
and the nudge on both weapons, on each seed set for the Rocket, but on Novice (0.493 against
0.488); the second share set lands in the same place. Before `patience` and `lead_miss` scaled,
on seeds 0-47 and the same Ace rows, Skilled's Rocket was 1149 / 2154 (0.533), and Novice's on
seeds 48-95 was 87 hits (sd 38) short of Ace: both moved as the trigger stopped waiting. The
Cannon alone orders the three per shot (0.821, 0.836, 0.861), Skilled's step over Novice about
2.5 sds pooled but +0.024 (0.009) on seeds 0-47 against +0.007 (0.008) on 48-95.

Omega and 2048: this is our driver's tuning, applied to every title alike, not a format or
asset finding (checked, applies: the same `Tuning` drives every title's race; measured on
Pulse only).

### Pads, and what an opponent does with a pickup

**Both classes of pad now cross every craft**, not only the player's. Each racer
keeps its own broadphase row and its own "which pad was I on last tick" edge; a
weapon pad's *refresh timer* stays shared, because it belongs to the pad, so a
craft that takes a pickup leaves the pad inert for whoever arrives next. An
opponent draws from the `ai` column of the shipped `<Pickupodds>` table rather
than the `human` one - a distinction the disc's own data makes. `front` and
`back` remain unreachable: they need race *positions*.

**What an opponent does with what it draws is a policy, and the original's fire
half is ported for the forward weapons since 2026-10-03** (`oag_ai::weapon_ai`,
[race-modes.md](race-modes.md#firing-on-the-originals-law-2026-10-03)); what follows
is the history and the rules that are still ours. `Data\XML\WeaponAIstats.xml` holds three values a weapon
- `useAgainstPlayer`, `useAgainstAI`, `absorb` - and `FUN_088518b4` reads them
every frame, compares them against a normalised random draw and writes the fire
request. So it is a **weighted random choice gated on an along-track range test**,
not the flat rule below. Porting it needs the reader named and its other inputs
read. Until then this is still invention, and it is
kept small enough to be obviously provisional: **Turbo is fired at once but only
where the driver is not braking, the line stays clear for as far as the boost
carries, and there is nobody close enough ahead to arrive in the back of**; a
**Rocket is aimed** - see [shooting at somebody](#shooting-at-somebody); and
**everything else is absorbed**, which pays energy into the pool.

**The second half of that Turbo rule was added 2026-08-11, and the measurement is
worth keeping.** "Not braking" is the driver's own braking horizon, and that
horizon is built from the speed the craft is doing *now*: a craft at 126 looks
about 160 units ahead, fires, and arrives at the next corner at 270 having never
looked at it. On `16_Track` one craft in a field of seven did exactly that and
left the circuit - **and it never touched a wall on the way**, so nothing in the
damage model saw a problem. `Driver::allows_speed` is the fix: it asks the same
cornering limit the throttle brakes against, for the *boosted* speed, over the
distance the boost covers. `TURBO_SPEED_RATIO` (2.2, in `race.rs`) was the
assumed speed-up, ours and a rule of thumb. **Superseded 2026-10-19**: the gate
reads the plan and a peak of `speed + 220`, see
[the Turbo gate reads the plan](#the-turbo-gate-reads-the-plan).

**It does not close the hole**: with the gate in, one craft in 28 craft-minutes
on `16_Track` still leaves the track after a Turbo. It is no longer gone for the
race - that measurement predates the rescues, and both halves of the grid are
recovered now (`Race::lost_off_the_circuit` for an opponent,
`Race::lost_off_the_track` for the player, who does the same thing with a Turbo
and was the last one left falling). What the gate is still for is the craft not
leaving in the first place: a recovered lap is not a lap it drove.

**`look_max` is ruled out, measured rather than reasoned.** The named suspect
was the lookahead ceiling (90 units - a third of a second at 270) capping the
ordinary steering/braking loop's horizon after a boost, separately from the
`allows_speed` gate's own unclamped one. `crates/game/examples/turbo_lookahead_sweep.rs`
tracks, for every Turbo an opponent fires, how far it strays from the spline
over the boost plus a short coast, at `look_max` 90 (today's value), 100, 110,
120 and 200 (the value past which the clamp cannot bind at any speed measured
on this circuit - see below). 32 seeds, seven opponents, a minute each -
224 craft-minutes, eight times the original measurement:

| look_max | Turbos fired | mean excursion | worst excursion | escapes |
| --- | --- | --- | --- | --- |
| 90 | 104 | 14.5 | 47.4 | 0 |
| 100 | 97 | 13.6 | 28.9 | 0 |
| 110 | 99 | 15.1 | 43.5 | 0 |
| 120 | 101 | 15.2 | 47.1 | 0 |
| 200 | 100 | 15.3 | 47.1 | 0 |

Flat across every setting, and **zero escapes at any of them** against a
456-unit rescue threshold on this circuit - the worst excursion measured,
47.4, is nowhere near it. Two things follow. First, `look_max` cannot be the
lever: raising it from 90 to 200 changes nothing about how far a boosted
craft strays. Second, the specific failure this section opened with did not
reproduce once, in a sample eight times the size of the one that found it
originally - the opponent respawn (reverted 2026-10-02: a wrecked opponent
stays down, which only removes a craft the gap was measured on) and the stall
rescue, both landed after this measurement was first taken, most plausibly
already cover what `look_max` was suspected of; only the stall rescue still does. The residual gap this section describes is not shown to
exist any more on `16_Track`; it has not been re-measured on other circuits,
and nothing here rules out a rarer event this sample size still missed.

Confirmed separately, from the same sweep: the arithmetic
(`look_min + look_speed * speed > look_max`) says the clamp can only bind
above 200 u/s at `look_max` 90, and the sweep's own max observed forward
speed - 321-322 u/s, consistent across every setting - means it *does*
bind occasionally even at `look_max` 120. `look_max` is exclusively a
boost-phase parameter: no craft in this sample ever drove fast enough
outside a Turbo to feel it.

**Widened to two more circuits, 2026-09-07 - the negative result above was
one circuit only, and the thread said so.** `turbo_lookahead_sweep` now also
sweeps `07_Track` and `09_Track`, 32 seeds each, at the shipped `look_max`
(90) only - the block above already settled whether `look_max` itself is the
lever, so this does not re-sweep it. Both are chosen, not drawn at random:
`07_Track` carries the disc's tightest measured arc (curvature 0.047, radius
21, admitting 33 units/s, where an *unboosted* craft already overspeeds it at
94 - see "The second was missing and it cost a circuit" above), and `09_Track`
is independently flagged twice elsewhere on this page as the worst case for
**end-of-run** shield. `13_Track` is deliberately
excluded despite being on the twelve-circuit list: its own authored-jump
pathology (see
["The `13_Track` Novice pathology, chased"](#the-13_track-novice-pathology-chased))
would confound a Turbo-excursion count with an unrelated failure.

| circuit | Turbos fired | mean excursion | worst excursion | rescue threshold | escapes |
| --- | --- | --- | --- | --- | --- |
| 16_Track | 55 | 13.6 | 36.3 | 456 | 0 |
| 07_Track | 28 | 12.0 | 42.4 | 393 | 0 |
| 09_Track | 51 | 11.1 | 22.1 | 414 | 0 |

**Zero escapes on all three**, including `07_Track`'s own tightest corner.
The escape this section opened with still does not reproduce - not just on
`16_Track`, but on the circuit picked specifically because it already
overspeeds a corner unboosted. Each circuit is 32 seeds times seven
opponents times a minute, the same 224 craft-minutes the original `16_Track`
sweep measured, so the two new circuits add **448 craft-minutes and 79
Turbos** (28 on `07_Track`, 51 on `09_Track`) on top of it - 672
craft-minutes and 134 Turbos total across all three, same result throughout:
the residual gap this section describes is not shown to exist any more.

One number moved between the two sweeps and is worth flagging rather than
silently reusing: this session's own re-run of `16_Track` at `look_max` 90
fired 55 Turbos (mean 13.6, worst 36.3, max speed 313.6) against the
2026-09-02 sweep's 104 (mean 14.5, worst 47.4, max speed 321-322) - fewer
than half. That is not a change made in this session; `crates/ai` moved
underneath the harness between the two runs (`look_speed` was lowered on
2026-09-06 to fix `13_Track`'s convergence lag, among other changes), which
plausibly changed how the driving reaches the Turbo trigger at all. It is
not a regression in what this table is checking: `race_ground_truth::
a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` still passes
all twelve clean with `01_Track` at its usual single respawn (index 794),
and no committed hash moved - this sweep only reads.

### The field burns

**Every craft has its own exhaust as of 2026-08-11.** There used to be one
`Exhaust` and it belonged to slot 0, so an opponent got the speed pad's *force*
and nothing on screen: seven craft drove the whole circuit dark.

`Race::exhaust` is now `[Exhaust; MAX_SHIPS]`, advanced per craft in
`RaceView::advance_exhausts` off *that* craft's thrust and *that* craft's speed - so
an opponent lifting for a corner dims while the leader on the straight does not.
Each craft also lays its own ribbon from its own `engine_flare` locator, carried
through its own pose, and arms its own boost plume: at the speed pad
(`ExhaustFlare_OnSpeedupPad`'s site, which the original calls from inside the
per-craft update), and on a Turbo it decides to spend.

Three things are worth stating about how it is put together, because each is a
decision rather than a detail:

- **One generator per craft, not one drawn from eight times.** Slot 0 keeps
  `EXHAUST_SEED` unshifted and an opponent takes `EXHAUST_SEED + slot`. A single
  shared stream would make the player's flicker depend on how many opponents the
  mode fields, so every exhaust number pinned against a single-craft capture
  would have moved the day a grid appeared behind it. Adjacent seeds are safe
  because `Rng::new` runs a SplitMix64 expansion before the first draw. Pinned
  by `the_players_flicker_does_not_depend_on_the_field_behind_it` and
  `the_field_does_not_flicker_in_lockstep`.
- **Still render-only state.** The array sits on `Race`, not in `World`, for
  exactly the reason one `Exhaust` did: it must not enter a snapshot a replay or
  a determinism hash reads. Eight of them change nothing about that.
- **The shared vertex buffers had to grow.** `oag_fx::exhaust` uploads every
  flare and every ribbon through one pipeline, and `Pipeline::upload` clamps with
  `min` - so an undersized buffer would have dropped the last craft's ribbon with
  nothing in the logs. `MAX_TRAILS` is the grid, `MAX_TRAIL_VERTICES` is eight
  ribbons, and `MAX_SPRITES` now carries its own arithmetic: eight flares plus a
  projectile and a blast flash per projectile slot, 40 of 48.

**Liveries landed 2026-08-15** (`crates/livery/src/lib.rs`), and with them
the per-slot nozzle this section used to want: `Setup::nozzles` is one locator
per slot, read off that slot's own hull, so each plume samples its own team's
UV keyframes rather than the player's. `Race::force_boost_state` stays slot
0's alone, deliberately - a pose comparison is against one captured craft, and
that is a capture-only synthetic warmup, not a field-wide mechanic.

### The field is placed

**Every craft counts its own laps as of 2026-08-11**, and the field can be
ordered. `oag_race::Standing` is the small per-craft thing - lap, distance round
the circuit, finish tick - that sits on every `Ship` and therefore inside the
world snapshot, so a replay reproduces the finishing order. `SimRace::places()`
returns all eight positions and `SimRace::player_place()` the player's.

**The lap rule is not written twice.** A lap is a wrap of the distance-along, and
the two-half `LapGate` is what stops a craft rocking over the line and scoring
one; both live in `oag_race::state` and `Standing` reaches them through
`wrapped_forward` and `LapGate::advanced`. The player's displayed lap is then
*assigned from* their standing rather than counted a second time. Two lap
counters that disagreed would put a craft in a position it is not in.

`RaceState` stays what it was: the player's clock, best lap, Zone counters and
finish condition. Those are the player's alone and are not per craft.

Ordering is finishers first (by when they finished), then racers by distance
covered, then **by slot index**. The last rule is not cosmetic - eight craft on
the grid are at exactly the same distance before anyone has a fix, and a
comparison that left that to chance would feed an arbitrary result into
simulation state.

**The place reaches the HUD as of 2026-08-11**, which is what makes any of this
visible: `Race::readout()` fills `place` from `player_place()` and
`Arcade_HUD.xml`'s `Position` group draws it. Two things had to be settled to get
it on screen, both on [hud.md](../ui/hud.md): the layout authors `Position` and
`TotalTime` at the *same* anchor, so one of them has to yield; and the field size
was being drawn without the place, so a single race showed `POS` beside a bare
`8`.

**And one real bug fell out of running it**, worth reading before trusting a
first-lap position: `Standing::distance` measured lap 1 from the start *line*,
while the grid straddles that line - the authored `Start Position` on `16_Track`
sits ~138 units before it and the eight slots run forward from there. So a craft
still on the grid read as almost a full circuit *ahead* of one that had crossed
and driven on. Measured on a real load: the parked player read `progress 4956` of
5,094 units against seven craft on 1,500, and was placed **first** while last.
The fix is one rule in `Standing::distance` - a craft whose lap gate has never
seen the near half has not reached the line yet, so its distance is negative -
and the same run now places that player 8th of 8.

### What an opponent still does not get

**This section has been wrong more often than any other on this page**, because
each stage that landed left it saying otherwise. Everything below was checked
against the code on 2026-08-17; check it again before trusting it.

What is still missing, and it is now a short list:
**adaptation between races**, which was blocked on per-opponent lap times and is
not any more. ~~And **anything at all happening when a craft is eliminated**~~ -
**it came back from 2026-09-16 to 2026-10-02, which was wrong**: state 5's `1.5` s and state 6's `0.8` s, then a
full pool and a place on the line. Measured live on 2026-10-02, the original's wrecked opponent stays in state 6 for good
([shield.md](../ghidra/functions/psp-pulse-usa/shield.md#state-6-measured-on-ppsspp-a-wrecked-ai-craft-stays-down-2026-10-02-pulse-state6)),
and `Race::tick_destroyed_craft` now leaves it down outside the Eliminator. The
player's *own* position is on screen; an opponent's is not - `PosTag0`-`PosTag7`
are eight fixed-position rows meant to list the field, not the runtime-anchored
per-craft tags an earlier reading of this line took them for (corrected
2026-09-08, see [hud.md](../ui/hud.md)). The anchor is not the gap: what each
row is meant to say is - no `idstring`, no `string`, content unread.

**What left this list, with what to look at instead of re-deriving it:**

| Left | When | Where it lives |
| --- | --- | --- |
| An exhaust of its own | 2026-08-11 | [The field burns](#the-field-burns) |
| A respawn when it falls off | 2026-08-12 | `Race::lost_off_the_circuit` |
| A weapon aimed at somebody | 2026-08-12 | `Driver::wants_to_fire`; since 2026-10-03 the original's law, `oag_ai::weapon_ai`, with the former as the fallback |
| Knowing the other craft are there | 2026-08-12 | `oag_ai::Field`, and the `courtesy`/`defence`/`caution` axes |
| Mistake injection, with a recovery behaviour | 2026-08-12 | `Driver::blunder`, `Driver::mistake`; the rate comes from `Difficulty::tune`, **not** from a config key |
| Difficulty selection | 2026-08-12 | `oag_ai::Difficulty`, and one `[ai] difficulty` key in `settings.rs` |
| A livery that is not the player's | 2026-08-15 | `crates/livery/src/lib.rs` |
| **A lap time of its own** | **2026-08-17** | `oag_race::Standing::best_lap_ticks` |
| **Being recovered when it stops** | **2026-08-17** | `RaceSim::stalled`, `race::STALL_SPEED` |
| **Reaction latency** | **2026-08-26** | [Reaction latency](#reaction-latency-a-driver-takes-time-to-notice) |
| **Coming back from a wreck in a single race** | **2026-09-16** | `Race::tick_destroyed_craft`, `race::eliminator::AI_RESPAWN_WAIT` |

**Two of those rows are narrower than they look.** The `[ai]` section holds
`difficulty` and nothing else - `rubberbanding`, `adaptive` and `mistakes` are
specified on this page and deliberately absent from `settings.rs` rather than
present and ignored, so the *block* is not built, one key is. And "difficulty
selection" means the scale is built and measured end to end on real geometry
(`difficulty_ground_truth.rs`, four levels ordered across five seeds); the
**pre-race menu row** for it is still in the believed-done-never-verified state
`HANDOVER.md` records.

**The lap clock is the one that unblocks something else.** A `Standing` now times
its own laps and keeps its own best, starting the clock at the craft's first
crossing of the line rather than at the standing start - which matters because
the grid is laid out behind the line and every slot is a different distance back,
so lap 1 timed from the start would be a different error for each craft. Slot 0
therefore carries two clocks, its `Standing`'s and `RaceState`'s, and
`the_standings_clock_agrees_with_the_players` is what stops them drifting apart.

**Being recovered when it stops** closed the hole the rescue left: it asks
whether a craft is *far from* its line, which catches one flying into open space
and misses one beached against the scenery at zero speed. A second dwell counter
watches for a craft that is stopped while asking to move and has not finished,
and puts it back after two seconds. See
[Where a craft comes off](#where-a-craft-comes-off-two-wrong-answers-and-the-measurement-that-settled-it)
for the measurement the two constants come from, and note what it does **not**
fix: `05_Track`'s racing line runs above its own collision surface for 134
samples, which is why a craft beaches there in the first place, and that is still
open.

**Craft-to-craft collision landed 2026-08-11**, and it was never an AI gap - the
engine had no two-body path for anybody. `Body_ResolveContactPair`
(`0x0884ef30`) is now read and reimplemented in `oag_physics::pair`; the recovery
is on
[contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md#body_resolvecontactpair-0x0884ef30-the-two-body-path).

The finding worth carrying: **a craft bounces off another craft with `e = 0.1`
and off the track with `e = 0.4`**, in the same build. The pair resolver hardcodes
its restitution where the one-body path reads the per-body field, it has a
separating-velocity gate the one-body path does not, and it applies **no
friction** at all. Track contact was already right and is untouched.

**Corrected 2026-08-25: `0x08815ccc` was mislabelled, and the "nothing to
recover" reading it supported does not hold.** `0x08815ccc` itself is still
`jr ra; nop` - it reports nothing, ever - but it is the *mesh*-against-mesh
narrowphase, not the box-against-box one a pair of craft dispatches to; craft,
being box colliders, never reach it. What a pair of craft actually dispatches
to is `Collision_BoxAgainstBox` (`0x0881702c`), which is **not** a stub: a
decompiled fifteen-axis oriented-box SAT that writes a real contact on
overlap. Whether it ever fires for two craft during a live race depends on two
gates (`world+0x5464`, each collider's own `+0x68` byte) that are still
unconfirmed - see
[contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md#0x08815ccc-is-a-stub-but-it-is-not-what-a-pair-of-craft-dispatches-to).
`pair::overlap` tests an oriented box against an oriented box over the hull's
own `<Misc width height length>`, which is what the shape kind says a craft
is - ours, provisionally, until that live check settles whether it is
approximating a real narrowphase or standing in for one that never runs.

It began as a sphere of half the hull's diagonal and that was **far too big** -
on a 4 x 2 x 8 hull the sphere reaches 4.58 units where the flank is 2 away, so
craft shoved each other while visibly apart. Reported from play; the box test was
the first fix and it was still too big, which is the second finding:

**`<Misc width height length>` is a bounding box, not the hull.** A real Pulse
craft measures `5.5 x 3.5 x 13`, and half that length - `6.5` - lands within a
whisker of the `6.45` bounding radius `oag-view` reports for the shipped Feisar
mesh. So the authored box *bounds* the model rather than tracing it, and a
Wipeout hull tapers hard toward the nose: at full size a craft collides along its
whole length at the width of its widest point, and two craft passing bump where
the models visibly miss.

`pair::HULL_SCALE` is the knob, and it is **ours with nothing behind it** - there
is no original to match, so only play sets it. The tests are written against the
constant rather than against literals, so retuning it moves one number and not a
test's meaning.

Still not armed: the `stun_timer` and its gate exist and nothing sets them,
because what posts the pending impulse at `entity->0x4c + 0x110` is still unread -
the two calls at the tail of the pair resolver are the candidates and they do not
rebase onto a function start, so they were left alone rather than guessed at.

### Reaction latency: a driver takes time to notice

Landed 2026-08-26, and it is the fourth of the six skill axes above - the last
of them that decides how a driver treats the craft around it.

**Nothing on the disc authors this and there is nothing to recover.** The
original's opponents are a thrust schedule keyed on the player's race position
and the gap to them, which this project [refuses to
port](#what-we-build-instead); the whole controller here is ours. So the number
to justify is a human's, not a hull's.

**What it does.** Until this existed a driver acted on `oag_ai::Field` the tick
the caller measured it: a rival that came alongside was covered on the frame it
got there, and one that appeared in the weapon cone was shot at on the same
frame. That is not a quick driver, it is one with no perception step at all,
and it is a large part of what makes a *slow* opponent still feel machine-like.
Each of the field's three channels - ahead, behind, alongside - is now held
back for `Tuning::reaction_ticks` after its occupant **changes**, and reads as
empty until then.

Three decisions inside that, each of which could have gone the other way:

- **The driver is told nothing, not something stale.** Holding the previous
  answer would mean carrying a copy of the field per driver - `f32`s in the
  world snapshot that would cost `Driver` its `Eq` - and it models the wrong
  thing anyway. Not having noticed is an absence, not a memory.
- **A channel *emptying* is acknowledged at once.** A driver still covering a
  rival that has dropped away reads as a bug; one late to spot an arrival reads
  as a driver. The asymmetry is deliberate and is the one place the axis is not
  symmetric in time.
- **A race place is never held back.** `Field::place` feeds the grudge in
  `Driver::stew`, and being annoyed about an overtake is a reaction to having
  *been* passed rather than a reaction time. The standings are not something
  seen out of a cockpit.

**The numbers**, in ticks at 60 Hz - a simple visual reaction is about a quarter
of a second, which is fifteen:

| level | ticks | seconds |
| --- | --- | --- |
| Novice | 24 | 0.40 |
| Skilled | 15 | 0.25 |
| Elite | 6 | 0.10 |
| **Ace** | **0** | **0** |

Zero at Ace for the same reason `Difficulty::mistakes` is zero there, and
**zero in `Tuning::default`**, so a caller that has not chosen a difficulty -
the closed-loop harness, a replay, `oag-trace` - still gets the competent
driver it always got.

**Measured, on the five-seed harness** in
`crates/raceplay/tests/difficulty_ground_truth.rs`, leader distance averaged over
five seeds, before and after:

| level | before | after | change |
| --- | --- | --- | --- |
| Novice | 6,444 | 6,338 | -106 |
| Skilled | 7,000 | 7,058 | +58 |
| Elite | 7,502 | 7,509 | +7 |
| **Ace** | **7,614** | **7,614** | **0** |

**Ace is identical seed by seed**, not merely on the mean - `[7474, 7698, 7656,
7459, 7784]` both runs - which is the one strong result in the table: a latency
of zero has to change nothing, and it changes nothing.

**The other three rows are not measurements of this axis, and the Novice one
is the trap.** Its five per-seed deltas are `-352, -11, -283, -90, +208` -
mixed in sign, on a harness whose own history records adjacent levels sitting
44 apart on a five-seed set. A mean of -106 against a spread that wide is not a
slow-down that has been demonstrated.

**And the mechanism says leader distance is the wrong witness here anyway.**
`Difficulty::temper` scales `trigger`, `ram` and `defence` by `aggression()`,
which is **zero at Novice** - so at the level where the latency is longest, the
only behaviours it can withhold are `caution` (a lift for a craft closing
ahead) and `courtesy` (a yield for one coming up behind), and both of those
*cost* distance. Withholding them for four tenths of a second makes a Novice
hold its throttle and its line a little longer, not less. What the axis buys at
that level is how the craft reads from the cockpit - one that tailgates and
takes a moment to move over - and distance round a lap does not see it.

What the ground-truth run establishes, then, is that the ordering still holds
and Ace is untouched. That the axis reaches the controls at all is
`driver::tests::reaction_tests`, which is where it is actually asserted.

**Where it lives:** `oag_ai::Reflex` on `Driver`, three arrays of integers, so
the snapshot stays `Copy` and `Eq` and a race replays. `Driver::drive` advances
the clock and `Driver::wants_to_fire` reads it, in that order within a tick -
which is a real coupling: a caller that asks whether a driver wants to fire
without having driven it that tick is asking a driver that has noticed nothing.
`Race::step_opponents` drives every opponent a few lines before it spends its
pickup, so in a race the two are the same tick.

### What is verified, and where

| Claim | Where | Runs in CI |
| --- | --- | --- |
| A craft driven round an oval tracks its line instead of weaving | `oag-ai`'s `tests/closed_loop.rs`, with the **real force law** on a flat plane | yes |
| The controller steers back toward its line, brakes for a corner, is damped by its own turn rate | `oag-ai`'s own tests, against a synthetic circle and straight | yes |
| Curvature reads `1/radius` on a circle | `line::tests::curvature_approximates_one_over_the_radius` | yes |
| Every opponent is stepped with controls a driver chose | `race::tests::the_opponents_are_driven_rather_than_parked` | yes |
| A grid of eight leaves the line, goes the right way, and is still on the track after ten seconds | `race_field_ground_truth::the_ai_drives_the_field_along_the_track` | **no** - needs a disc image. **Run and passing as of 2026-08-11.** |
| Two runs of one race stay identical, drivers included | `race_field_ground_truth::a_driven_field_replays_identically` | **no** - needs a disc image. **Run and passing as of 2026-08-11.** |
| The field is placed, and being further round earns a better place | `race_field_ground_truth::the_field_is_placed_by_how_far_round_it_is` | **no** - needs a disc image. **Run and passing as of 2026-08-11.** |
| Seven seeded drivers hold seven different parts of the corridor, and the field strings out | `oag-ai`'s `closed_loop::a_field_of_seeded_drivers_does_not_drive_one_line` and `..._strings_out`, on the oval with an invented corridor | yes |
| A seeded driver stays inside the corridor, and the same seed drives the same race | `oag-ai`'s `closed_loop::a_seeded_driver_stays_inside_the_corridor`, `the_same_seed_drives_the_same_race` | yes |
| The drift is smooth, bounded, and different per seed | `noise::tests`, five of them | yes |
| The field spreads across the **disc's own** corridor, both sides of the line | `race_field_ground_truth::the_field_spreads_across_the_ai_corridor` | **no** - needs a disc image. **Run and passing as of 2026-08-11**: seven craft spread **16.6 units** across a corridor with 10.5 to spare either side of the line. |
| The differential holds a corner the steering alone cannot, and does not ring | `closed_loop::a_differential_holds_a_corner_the_steering_alone_cannot` and `..._does_not_ring`, on a 60-unit oval with the airbrake fixture | yes |
| And stays out of the way where the craft could already make the corner | `closed_loop::a_differential_barely_touches_a_corner_the_craft_can_already_make` | yes |
| The differential brakes the side the nose is turning toward, is dead inside its deadband, waits for the loop to run out of lock, and never acts on corner exit | four tests in `driver::tests` | yes |
| A yaw request never cancels the brake it is layered on, and survives a craft already braking flat out | `driver::tests::a_differential_never_cancels_the_brake_it_is_layered_on` and `..._survives_a_craft_already_braking_flat_out` | yes |
| Braking starts at the floor rather than an epsilon, and climbs with the overspeed | `driver::tests::a_brake_climbs_with_the_overspeed_and_never_starts_below_the_floor`, `a_driver_never_brakes_below_the_floor` | yes |
| **The default closed-loop fixture has no airbrakes at all** | `closed_loop::the_default_fixture_has_no_airbrakes_and_the_regression_bounds_know_it` | yes |
| And the airbrake fixture is not inert either | `closed_loop::the_airbrake_fixture_actually_slows_and_yaws_a_craft` | yes |
| **The balanced pilot reproduces the pre-pilot personality bit for bit** | `pilot::tests::the_balanced_pilot_reproduces_the_personality_that_shipped_before_pilots_existed`, against literals captured at `fd35d8f` | yes |
| Every pilot consumes the same draws in the same order, and a fixed span or lean still spends its draw | three tests in `pilot::tests` | yes |
| Seed zero is the plain line-follower whatever the pilot, and no pilot asks for more grip than the hull has | `pilot::tests::seed_zero_is_the_plain_line_follower_whatever_the_pilot`, `..._no_pilot_asks_for_more_grip_than_the_hull_has` | yes |
| Which pilot a slot draws does not track its personality seed | `pilot::tests::the_pilot_a_slot_draws_does_not_track_its_personality_seed`, over 400 races | yes |
| All four pilots get round the oval on **both** handling fixtures, and the aggressive one out-runs the shy one from every seed | `closed_loop::every_built_in_pilot_gets_round_the_oval`, `an_aggressive_pilot_gets_further_round_than_a_shy_one` | yes |
| An inside line leans into a corner and does nothing on a straight | `driver::tests::an_inside_line_leans_into_the_corner_and_not_on_a_straight` | yes |
| A shy driver moves away from the craft behind it and an aggressive one covers it | two tests in `driver::tests` | yes |
| Equal courtesy and defence cancel instead of fighting | `driver::tests::equal_courtesy_and_defence_cancel_instead_of_fighting` | yes |
| Neither yielding nor blocking happens mid-corner, and the gate scales rather than switching | `driver::tests::neither_yielding_nor_blocking_happens_mid_corner` | yes |
| A rival beyond awareness range, or squarely astern on a straight, is not reacted to | two tests in `driver::tests` | yes |
| A driver lifts for a craft it is closing on, and one with no caution does not | `driver::tests::a_driver_lifts_for_a_craft_it_is_closing_on` | yes |
| Each difficulty's **leader** covers more ground than the one below it, on real geometry | `race_ground_truth::every_difficulty_is_quicker_than_the_one_below_it` | **no** - needs a disc image. **Run and passing 2026-08-11**: 6075 / 6911 / 7302 / 7857, nothing wrecked. |
| **A driver that sees nobody drives exactly the line it did before stage 3** | `driver::tests::a_driver_that_sees_nobody_drives_exactly_the_line_it_did_before`, over all four pilots | yes |
| Two craft that can see each other do not converge, and a yielding leader gives way where a covering one does not | `closed_loop::two_craft_that_can_see_each_other_do_not_converge`, `a_yielding_leader_gives_way_where_a_covering_one_does_not` | yes |
| The field a driver sees excludes itself, orders rivals correctly, and is empty on a track with no ring | four tests in `race::tests` | yes |
| The built-in pilots disagree about yielding rather than merely declaring it | `pilot::tests::the_built_in_pilots_disagree_about_yielding` | yes |
| A driver that loses a place is provoked and calms down again, and one that gains a place is not | three tests in `driver::tests` | yes |
| **A craft placed for the first time is not treated as having been overtaken** | `driver::tests::a_driver_that_has_never_been_placed_is_not_provoked_by_its_first_placing` | yes |
| Provocation is capped however often a driver is passed, and a provoked driver covers harder | two tests in `driver::tests` | yes |
| A ram goes toward the craft alongside, waits for the physics' own lockout, and never goes toward a corridor edge it has no room for | seven tests in `driver::tests::ramming_tests` | yes |
| **And it goes at the player and never at another opponent** | `ramming_tests::a_ram_goes_at_the_player_and_never_at_another_opponent`, over all seven opponent slots | yes |
| **And the room it measures is the craft's own, not the line's** | `ramming_tests::a_ram_measures_its_room_from_the_craft_and_not_from_the_line` | yes |
| The same gate holds on real geometry, and a ram rarely throws the rammer out of the corridor | `ram_ground_truth`, two tests | **no** - needs a disc image. **Run and passing 2026-08-24**: 27 shifts over six races, none under the clearance, 2 ending outside. |
| `Driver` stays `Copy + Eq`, which is what keeps it in the world snapshot | `driver::tests::a_driver_stays_copy_and_eq`, a compile-time guard | yes |
| A roll is uniform, per-tick independent, and its streams disagree | five tests in `noise::tests` | yes |
| A driver fires at a craft ahead and inside its cone, and not at one beside it, out of range, at point-blank, or round a corner | six tests in `driver::tests` | yes |
| A trigger-happy driver fires sooner than a cautious one, and a provoked one sooner than it did calm | two tests in `driver::tests` | yes |
| **An opponent's rocket is owned by the slot that fired it** | `race::tests::an_opponents_rocket_is_owned_by_the_slot_that_fired_it` | yes |
| **The aiming gates actually open on real geometry** | `race_field_ground_truth::an_opponent_fires_at_a_craft_ahead_on_a_real_circuit` | **no** - needs a disc image. **Run and passing 2026-08-11**: 159 rockets from six of seven opponents in two minutes. |
| A pilot file round-trips, and one with an impossible commitment, a reversed range, an unknown key or a bad lean is rejected **by name** | six tests in `pilots::tests` | yes |
| The roster is sorted by name rather than by the filesystem, and a file may replace a built-in | two tests in `pilots::tests` | yes |
| Two pilots differing in one number digest differently, and no built-in digests to zero | two tests in `pilots::tests` | yes |
| **The suite never reads the developer's own pilot directory** | structural: every test goes through `parse` or `load_from` with a path it made itself | yes |
| **The determinism scenario flies no pilot**, so its constants cannot become machine-dependent | tripwire in `determinism::the_run_visits_the_paths_it_claims_to_cover` | yes |
| A branch the lap never drives is not in the AI line, and the lap's own path order is not the file's | `race::tests::a_branch_the_lap_never_drives_is_not_in_the_ai_line`, `course::tests::an_alternate_branch_is_left_off_the_ring` | yes |
| **A track whose lap drives every path maps a line index onto itself**, which is what says the two index spaces agree where they should | `race::tests::a_track_whose_lap_drives_every_path_maps_a_line_index_onto_itself`, `..._a_track_with_no_ring_still_gets_every_sample_in_file_order` | yes |
| A driver's index reads the sample the lap puts there, and one past the end wraps to the start | `race::tests::an_ai_index_reads_the_sample_the_lap_puts_there` | yes |
| Eleven of twelve circuits complete a lap and six manage a clean one | `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` | **no** - needs a disc image. **Run and passing 2026-08-12.** |
| **Three circuits have track under every sample of their racing line, and nine do not** | `race_ground_truth::the_racing_line_has_track_under_it_where_it_is_known_to` | **no** - needs a disc image. **Run and passing 2026-08-12**: 16, 03 and 04 at zero; the other nine between 5 and 134 samples. |

`race::tests`' craft is built on `Handling::ZERO` with an empty collision world,
so no force law runs there at all and those tests assert only that the controls
reached the physics. `closed_loop.rs` does run the real force law, but on an
infinite flat plane with invented handling - it says the controller is stable
against a plant of the right *shape*, which is the property that was broken.

**And `closed_loop.rs`'s default fixture has no airbrakes**: `handling()` ends
`..Handling::ZERO` and sets neither `airbrake` nor `brakes`, so the ramped
airbrake states never leave zero, `ShipState::brake` never rises, and every
`imbalance` term is zero. Braking there is `thrust = 0` and nothing else, and
every number that file quotes - the 84.1 against the 7.3 included - was measured
on a craft whose airbrakes do nothing. Anything about airbrakes needs
`handling_with_airbrakes()`, which is a second fixture on purpose: extending the
first would silently re-baseline the regression the file exists for.
**Whether the field actually drives a circuit is the ground-truth pair, and
nothing else.**

The wall-to-wall weave was reported from the running game, not caught by a test.
`closed_loop.rs` was then written, watched failing at **84.1 units** of peak
error from the line, and is at **7.3** after the rewrite. That is evidence the
structural fix works; it is not a substitute for looking at the screen.

**The two disc-backed tests were run for the first time on 2026-08-11 and both
pass**, on `16_Track` off a real image. Until then they had only ever been
compiled. Every claim about a full grid actually getting round a circuit rests on
that run and on nothing earlier.

Nothing anywhere asserts a lap time. There is no measurement of the original's
opponents to compare against, and the speed law is this project's own.

**The single-file report was from play too, and the numbers behind the fix were
measured on real data rather than asserted.** Driving `16_Track` for a minute,
four race seeds, seven opponents each: with one shared personality every craft
peaked at **13.0-13.7 units** from the line - seven craft doing the same thing to
within a decimetre - and with seeded personalities they peak at **11-22**, on
both sides of the line. The same runs are where the Turbo departure above was
found, and where the claim that it is now one craft in 28 rather than zero comes
from.

## The clean-Ace board: every circuit, every speed class, wall contact counted

Added 2026-09-12. Until then **every solo measurement this project had ever
taken was at `VENOM`**, and nothing in the harness measured wall contact at all
- `Solo` carried best lap, respawns, laps and `lost_at`, and no shield. The
standard the board is written against is the user's own: an Ace should lap
every circuit, in every class, alone, without touching a wall.

The harness is `crates/raceplay/tests/ai_clean_lap_board.rs` - `#[ignore]`d,
`OAG_SWEEP`-gated, printing rather than asserting, for the reason `sweep_grip`
and `sweep_curvature_span` both give. Forty-eight rows of five simulated
minutes is 42 s of wall clock in release.

### What it counts, and why not the obvious thing

**Contacts, not inbound impacts.** `oag_physics::ShipState::wall_contact_prev`
is `WallResponse::impact`, an inbound test (`normal_speed < 0.0`), and a craft
grinding along a wall stops being inbound long before it stops being in
contact. Measured on `07_Track` at VENOM: **1,445 contact ticks against 1,378
inbound**, so the inbound reading undercounts by 5 %.

**Charged damage, not a shield delta.** The pool also moves for barrel-roll
charge and shield pads, which is exactly why `07_Track` was for a long time the
only circuit whose wall attrition could be read by hand at all. `RaceSim`
sums `oag_physics::damage::contact_damage(impulse_sum, rules)` - the quantity
physics itself charges - so the wall's share is separated structurally rather
than by subtraction. It is what the wall *charged*: a craft at zero shield is
charged the same and loses nothing, so it is always reported beside the
end-of-run pool and never instead of it.

**A contact counted is a wall by construction.** `oag_physics::wall::responds`
excludes `Floor` and `MagFloor`, so a `WallResponse` contact can only be
`Surface::Wall` or `Surface::Reset`. That is a surface-tag test and strictly
stronger than the `|n.up|` near-zero geometric proxy a by-hand reading needs.

**The counters are gated on the craft still racing.** `step_opponents`
*releases* a wrecked opponent rather than skipping it, so `oag_physics::step`
keeps integrating a hull settled against a wall, at a frozen `driver.index`.
Ungated, `10_Track` at PHANTOM read 7,157 contact ticks against 328 after a
change that *halved* what the walls charged it, and `07_Track` charged 122.05
against a pool of 95.00 - both the wreck, not the driving. `racing_ticks_of` is
the denominator, and `charged` saturates at the pool on a dead row, so it
discriminates between living rows only.

`Mode::SINGLE_RACE_LAPS_BY_CLASS` is `[3, 4, 4, 5]`, so a PHANTOM race is two
laps longer than a VENOM one at a higher speed. Eighteen thousand ticks holds
every class, but a craft that crosses its last line stops being `Racing` and
coasts, so the board carries a `fin` column: a row measured past the flag is
not comparable with one still racing.

### The team axis, and the constant it retired from one of its two jobs

`Tuning::max_turn_rate` was one global constant, `1.8`, doing two unrelated
jobs: a clamp on the turn rate pure pursuit may *request* in `Driver::steering`,
and the kinematic corner-speed limit `max_turn_rate / k` in
`pace::corner_target`. The first is a permission. The second is a claim about
what a hull can do, and it was wrong for **every craft on the disc**.

The yaw axis's steady state is `omega = steer * Turning.amount / (damping *
I_yy)`. `I_yy` is **not per-craft**: the inertia box `(12, 8, 12)` and the mass
`0.9` are code literals at a single call site in the ship-entity constructor
(see `oag_physics::forces::YAW_INVERSE_INERTIA`, which carries the
disassembly), and `Misc` `width`/`length`/`height` reach the *collider*, not the
tensor. So every craft has `I_yy = 21.6` and the only per-craft term is
`<Turning amount>`. Read off `handlingstats.xml` for all eight teams and all
four classes:

| team | `Turning.amount` | ceiling (rad/s) | against 1.8 |
| --- | ---: | ---: | ---: |
| Feisar | 1.80 | 1.6667 | -7.4 % |
| Assegai, AG Systems | 1.68 | 1.5556 | -13.6 % |
| Qirex | 1.55 | 1.4352 | -20.3 % |
| EGX, Goteki | 1.42 | 1.3148 | -27.0 % |
| Triakis, Piranha | 1.30 | 1.2037 | -33.1 % |

**`Turning.amount` is identical across the four speed classes** on all eight
teams, so team and class are independent axes. And **no craft reaches 1.8** -
the corner limit asked every one of them for a speed its hull could not rotate
at, by 7 % on the best team and 33 % on the worst. The 1.5556 row is the one
measured by hand on `07_Track`, and
[engine.md](../ghidra/functions/psp-pulse-usa/engine.md) measures the
*original* hull at 1.42-1.51 under full lock, so the arithmetic lands within a
few per cent of the original's own behaviour.

This settles the caveat the `max_turn_rate` sweep table ("Tuning sweep tables") carries -
that the curve "flattens either side of 1.8 rather than continuing to improve,
which is the shape of a constraint that has stopped binding". **The constant
was the wrong shape, not the wrong value.** That sweep measured the steering
clamp, where 1.8 really has stopped binding; the same number was silently doing
a second job where it could never bind correctly.

So `Context::yaw_ceiling` now carries the flown craft's own number,
`oag_ai::hull_yaw_ceiling` derives it, and `corner_target` takes `min(hull,
tuning.max_turn_rate)` - the permission still caps, so `Difficulty::tune`'s
ladder survives and a Novice does not corner like an Ace. `Driver::steering`'s
clamp is deliberately left on `max_turn_rate`: lowering *that* is what the 1.2
row of its sweep measured as worse.

Board-wide, over all 48 rows:

| class | contact ticks | wall-charged (capped) | end-of-run pool | respawns | eliminated | racing ticks |
| --- | --- | --- | --- | --- | --- | --- |
| VENOM | 1,252 -> **1,154** | 255.5 -> **224.4** (-12.2 %) | 838.9 -> **908.0** | 1 -> 1 | 1 -> 1 | 210,968 -> **212,844** |
| FLASH | 2,008 -> **3,305** | 476.7 -> **432.5** (-9.3 %) | 655.7 -> **684.7** | 1 -> **7** | 2 -> 2 | 205,552 -> **206,865** |
| RAPIER | 3,124 -> **2,764** | 869.6 -> **726.7** (-16.4 %) | 255.9 -> **382.9** | 4 -> **13** | 5 -> **3** | 180,175 -> **195,135** |
| PHANTOM | 4,627 -> **3,701** | 1032.2 -> **893.7** (-13.4 %) | 101.4 -> **216.0** | 17 -> **14** | 4 -> **5** | 185,171 -> **173,027** |

**The totals above cap each row's charge at its own 95-unit pool, and the
uncapped ones are different enough to matter.** The `Racing` gate stops a
*wreck* accruing; it does not stop a craft that is still racing at **zero**
shield, where `damage::subtract` clamps the loss to nothing while the counter
keeps charging. Uncapped, the boards carry 277.3 and 96.5 units of over-pool
charge and the cut reads 18.5 %; capped it is **13.5 %** (2,633.9 -> 2,277.3),
and part of even that is fewer rows being ground alive at zero rather than fewer
walls hit. Capped is the honest number.

Charged shield falls at every class, the end-of-run pool rises at every class,
contact ticks fall at three of four, and **zero-contact rows double, 2 -> 4**. Eliminations go 12 -> 11. **The price is
lap time, 0.5-3.0 s a circuit, and respawns, which rise 23 -> 35 board-wide**: a
craft that brakes earlier wedges at low speed and is rescued, where before it
crashed at speed and was charged for it. Nothing on the board or in the gate
asserts on lap time, so no measurement here separates "the AI is slower" from
"the AI is correctly slower".

`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
stays twelve clean with `01_Track`'s single pre-existing respawn at driver
index 794, and both field ground-truth tests stay green.

### Where the board stands

**Four of 48 rows meet the standard**: `03` at VENOM and FLASH, `02` and `10`
at VENOM, each with zero wall contact - up from two before the change.
`07_Track` is the weakest row at every class and `13_Track` the second weakest. The full per-row table, the worst
cluster on each row and the open residuals are in this thread's handover file
rather than here, because they move every time the driver does.

## The differential airbrake never fires in a hairpin, and the reason is a latch

Added 2026-09-12, from a player report: the airbrake was visible but "for
U-turns I'd still expect it to be used more heavily, more akin to how one would
*drift*". It is worse than timid.

`what_the_airbrakes_do_through_a_hairpin` dumps the **ramped** `ShipState`
airbrake values tick by tick through `07_Track`'s documented 2,150-2,199
cluster, the tightest corner on the board's worst row. Lone Ace at VENOM,
**`L = 0.0` and `R = 0.0` on every tick** while the craft accelerates 99.6 ->
138.1 units/s at full lock, `grounded` 1.00 throughout, into the wall. Not
capped - zero. So `Tuning::trail_max`, the obvious first candidate, is a ceiling
on a quantity that never leaves zero and cannot be the constraint.

### Which of `trail`'s five gates, measured

Instrumented, run, reverted. 6,000 ticks:

| gate | rejects | share |
| --- | ---: | ---: |
| `recovering` | 0 | - |
| `curvature <= trail_curvature_floor` | 0 | - |
| **`curvature < peak * trail_exit_decay`** | **4,486** | **74.8 %** |
| `steer.command < trail_saturation` | 1,287 | 21.5 % |
| `rate_error <= trail_deadband` | 0 | - |
| **fires** | **227** | **3.78 %** |

Through the hairpin four of the five pass - `cmd = 1.000`, full lock, with
`rate_error` 0.22-0.53 rad/s, exactly the state the differential exists for.
The exit gate rejects it on `k = 0.0139` against a bound of `0.0320`.

### The root cause

`pace::track_peak_curvature` resets the high-water mark when curvature falls to
`trail_curvature_floor` - "since the line last went straight". **On this disc's
geometry the line never goes straight by that definition**: the smallest
windowed curvature in 6,000 ticks is `0.00127` against a floor of `0.00100`, and
the reset fires **zero** times. The mark becomes a monotone running maximum over
the whole race, latching at `0.04566`, so the exit gate really means "this is
not the tightest corner seen so far this race" - true almost everywhere after
lap one.

### The fix works and does not pay, which is the finding

`Tuning::trail_peak_decay` makes the mark leaky. At `0.99` the exit gate's share
falls **74.8 % -> 24.2 %** and the differential fires **3.78 % -> 11.58 %**.
Board-wide it is *worse*: every leak value costs contact ticks and end-of-run
shield against the latch and buys 0.16 s of mean lap. The full sweep is on
[`Tuning::trail_peak_decay`], which ships at `1.0` - no behaviour change, with
the measurement beside the constant.

**Why**: `trail` spends the differential *reactively*, once `trail_saturation`
says the steering loop has already run out of authority, and it "cuts lateral
grip exactly as hard as holding both sides would". Spending grip without
**banking** the higher corner speed it permits is a pure loss. The speed is
banked only if `corner_target` raises its target *because* the differential is
planned - `v = omega_steer / (k - C)` from the section above - and it does not.
This is evidence for that change, not against it.

And the hairpin stays shut even with the leak, for a second reason already on
the board: the windowed curvature **falls monotonically** through it, `0.01387
-> 0.00770`, so the estimator tells the driver the corner is opening while the
craft is at full lock hitting a wall. That is the same understatement the
`curvature_span` residual names, now feeding a second consumer. The gate's logic
is not wrong here; its input is.

## A valley is not a corner

Added 2026-09-30, from the AI lane that followed the airbrake scale fix
([engine.md](../ghidra/functions/psp-pulse-usa/engine.md#the-raw-steerx-is-on-the-100-scale-too)).
That fix made `oag_physics::airbrake::evaluate`'s forward term 100x stronger,
and three `ai_clean_lap_gate` rows went `CleanLap` to `Died` (`05_Track` FLASH
and VENOM, `14_Track` RAPIER) and `difficulty_ground_truth` went red. The
working theory was that the drivers, tuned against the weak term, now arrive
too fast. **It was mostly wrong**, and what replaced it is worth keeping.

### What the airbrake fix did not do

- **The AI has no model of the airbrake drag.** `oag-ai` emits `steer_x` on
  `-1..=1` like a player's snapshot and the physics does the `x100`, so nothing
  in the crate assumed the old scale and there was nothing to update.
- **It did not make the field drive into corners faster.** Over the 48 rows
  of the board, the mean clean-lap time per row moved by 16 ticks or less on
  every circuit, and contact ticks by under 100 on nine of twelve. `05_Track`
  carried the regression (537 to 5014, four classes), `07_Track` rose by 265
  and `13_Track` fell by 854.
- **Removing the differential does not undo it.** `trail_max = 0` turns
  `05_Track` VENOM back to `CleanLap` and kills `10_Track` and `04_Track` RAPIER
  instead, with `05_Track` FLASH and `14_Track` RAPIER still `Died`.

### What `05_Track` does

The fatal spot is a crest lip at about `(-651, 68, -517)`, reached up a hill from
`(-411, -5, -537)` on a straight, **with no airbrake held**. Traced, lone Ace at
VENOM, every pass of it on the pre-fix and post-fix trees:

| forward speed at the lip (units/s, about) | result |
| --- | --- |
| 70.9 to 73.5, ten passes across both trees | clears |
| 69.0 | clips: forward speed 68 to 18 in one tick, the craft slides back down and wrecks |

So the lip needs about 70 and the driver arrives at 71-74: a knife edge that
already existed. The airbrake change only moved lap 3's arrival down by 3.

The reason the arrival is that low is the driver braking for the hill. At the
foot, `Line::curvature` read the line levelling into the climb as a bend of
`0.013` (a radius of 75) and `corner_target` answered 117 against a speed of
126, so the Ace lifted and tapped both airbrakes for 14 ticks, losing 7 units/s
before a climb that takes out 50 more on its own.

### The change

**A pitch change is a corner only where it is convex.** `Line::curvature` now
reads `hypot(yaw, crest)` (`bend_angle`): the yaw is the turn between the chords
flattened onto the ground plane (world Y up), and `crest` is how far the climb
angle *falls* from one chord to the next. The foot of a hill and the bottom of a
drop are concave - the hover spring presses the craft into the road and nothing
is asked of its yaw - so they read straight. A crest or a drop's lip still reads
as a bend, because the craft leaves the road over it. A chord steeper than sixty
degrees keeps the plain angle between chords. Every other consumer of
`curvature` (the boost gate, the rocket gate, the differential's exit gate)
reads the same number, which is why it is changed in the estimator and not at
the brake.

**Chosen, not measured**, and it revisits two earlier commits. `e3b665f4`
discounted every pitch change and was narrowed to gaps in `3e169765` because it
"took crests faster everywhere and killed three more rows". Keeping the convex
half is what that experiment lacked: flattening both halves on this tree
(experiment, not shipped) fixed the three rows and killed `10_Track` RAPIER and
`09_Track` PHANTOM, and the convex-only version killed neither.

### The board

`ai_clean_lap_gate`, 48 rows, lone Ace, three states on the same code but for
the airbrake line and this change:

| | pre-airbrake-fix | post-fix | valley change |
| --- | ---: | ---: | ---: |
| `Died` rows | 11 | 14 | **10** |
| contact ticks, all rows | 13340 | 17357 | 13834 |

`05_Track` VENOM and FLASH and `14_Track` RAPIER are `CleanLap` again. **One row
is worse than before the airbrake fix: `07_Track` FLASH, `Died` to `Eliminated`**
(contact 854 to 869, not traced). `06_Track` and `09_Track` lap 1-2 s quicker on
every class they were `CleanLap` on. `13_Track` RAPIER and PHANTOM took more
contact (1129 to 1555, 641 to 1347), already `Died` either way.

`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
stays all twelve clean, and `05_Track`'s respawns are **0**, where they were 1
before the airbrake fix and 3 after it. `07_Track` still respawns once (at tick
1949, where it was 715).

### What this does not fix

- **Ace against Elite is thin.** `difficulty_ground_truth` is green at the
  unchanged `2.0 %` tolerance, with Ace **1.85 %** under Elite on the five-seed
  leader mean (6725 against 6852; 0.66 % before the airbrake fix, 2.14 % after
  it). Ace is below Elite on four of the five seeds, and the field's own mean is
  close to a tie, so the ordering is the pace-ceiling effect the test's own
  comment records and not a driving fault this change removes.
- **The crest lip is still a knife edge.** The driver now arrives with margin,
  but a craft that arrives below about 70 on a slower class or after a
  collision clips it, and once it has, **neither rescue fires**: it climbs and
  slides back on a cycle of about 60 ticks for up to 5,000 ticks, never stopped
  for two seconds and never far from its line. That is race rules, not driving,
  and not attempted here.
- **`05_Track`'s racing line still runs above its own collision surface for 134
  samples** ([above](#the-clean-ace-board-every-circuit-every-speed-class-wall-contact-counted)),
  a separate open fault.

## The speed plan

Added 2026-10-03 (lane `pulse-ai-speedplan`), against the
standard: *the AI should do perfect laps at almost full speed and
airbrake use.* **Ours, not the original's**: the original's opponents take
their speed from a schedule keyed on the player (see
[what we build instead](#what-we-build-instead)); this uses nothing a player's
craft does not have. Every constant below is **chosen, not measured**, and
carries no confidence score.

### What it is

`oag_ai::SpeedPlan` is a speed per racing-line sample, learned at race start
by driving the authored line in **our own physics** - the same
`oag_physics::step`, the same collision, the same handling, the race's own
pads, reset volumes and four-second airborne rescue. `Race::start` builds one
reference plan from opponent slot 1's grid pose, and every other hull on the
grid gets it re-learned for itself ([a plan per hull](#a-plan-per-hull-2026-10-13)). `crates/ai/src/plan.rs` and `plan/brake.rs`:

1. **Calibration.** Full throttle from the grid, then full symmetric
   airbrake from the fastest point; the deceleration actually seen is binned
   by speed (10 u/s bins, 80 % of it banked). A first guess the search
   corrects, not the arbiter.
2. **Learning, two laps from the grid.** The neutral driver
   (`Driver::default()`, seed 0, the top level's `Tuning`) steers; the plan
   decides throttle and the symmetric brake (`plan::longitudinal`); the
   driver's own differential is kept and folded on top (`plan::airbrakes`).
   A **failure** is what the race would see: a wall contact (the clean-lap
   board's own `contacts > floor_contacts`), a wreck, leaving the rescue
   distance, a reset volume, more than 4 s airborne, or a stall. On a failure
   the ceilings over the last 45 *grounded* ticks are lowered to 0.96 of
   `min(speed done, ceiling)` - harder each third retry at the same spot -
   the backward pass re-derives the braking zones, and the run rewinds to a
   checkpoint before the earliest sample whose target moved.
3. **Backward pass.** `v0^2 = v1^2 + 2 a ds` from each sample to the one
   before, `a` off the calibration, twice round the ring, never through a
   *held* sample, and nothing above 1,000 u/s.
4. **Jumps.** A wall touched after more than 0.5 s in the air with braking on
   the run-up marks the run-up *held*: ceilings lifted, nothing brakes through
   it. A stall at full throttle all along is beyond any plan: the craft is put
   back past the spot the way the race's rescue would, and on the flying lap
   the spot is recorded as unresolved.
5. **Verification.** Two laps from the grid following the finished plan,
   nothing learned. **The race only uses a plan that verified clean** - no
   wall, no rescue; otherwise its opponents keep the corner model
   (`pace::corner_target`) and the loader log says so.

### What a driver does with it

`Context::plan` carries it. With a plan, the target speed is the plan's
lowest target over the next `6 x patience` ticks of travel (the airbrake
ramp), times **`sqrt(grip_believed x commitment)`, capped at one** - the
difficulty table's own corner-speed fractions, 0.55 / 0.69 / 0.84 / 1.00 from
Novice to Ace. Novice and Skilled also hold **0.88 and 0.96 of the plan's
verified pace** everywhere (`Difficulty::pace_share`), because the plan leaves
most straights unlimited and a corner margin alone shrank the ladder to
0.95 / 0.99 / 1.00 / 1.00 of the Ace's distance. Calibrated against
`difficulty_ground_truth` on the corner model (0.865 / 0.96 / 1.00 / 1.00);
with the share it reads 6038 / 6706 / 7074 / 7160, strictly ordered.

**A pilot's line is a handicap on a plan.** `Personality::spent` blends the
driving axes - line bias, wander, inside line, lookahead, patience,
differential, width - toward neutral by `(1 - margin) / 0.452`, so a balanced
Ace drives the plan's line exactly and a Novice keeps all of its character.
Commitment stays the margin; courtesy, defence, caution, ramming, weapons,
provocation and the barrel roll are untouched, and so are the social terms
(yielding, blocking, the contact floor) and mine avoidance. Measured on the
96 lone rows: the plan with full character was clean on 15, gating only the
lateral axes on the plan's slack ahead 15-23, all lateral axes off 45, and
every driving axis spent 84; a pilot's own lookahead alone put `06_Track`
FLASH into the wall at samples 723-740 every lap, under the plan's own pace.

**And in traffic a pilot is a pilot again.** A field of Aces all on the
plan's one line at its one pace ran nose to tail:
`craft_sticking_ground_truth` went 1,558 -> 2,101 overlapped pair-ticks,
1,420 of them sustained, past the old pathology's 1,062. So the share spent
is `max(level, traffic)`, `traffic` rising from zero at a 40-unit gap to one
at contact with the nearest rival noticed. It reads 523 (275 sustained); a
lone craft has nobody and is unchanged. The cost is field wall contact,
32,440 without it and 39,804 with it (49,833 at a 120-unit range).

### What it buys

Same harness before and after, `crates/game/tests/ai_speed_plan_sweep.rs`:
24 layouts (12 forward, 12 reversed) x 4 classes, Ace, `SingleRace`, 18,000
ticks or the finish, team the title default (Assegai). **Clean** is a row
with no wall contact, rescue or death. Shield is reported twice: **per lap**
is the mean pool lost per completed lap, **end** the pool when the run stops.

| scenario | class | clean | contact ticks | respawns | destroyed | mean best clean lap | per-lap shield lost | end-of-run shield |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| lone | VENOM | 4 -> **21** of 24 | 1,332 -> 75 | 0 -> 0 | 0 -> 0 | 42.1 -> 39.3 s | 3.6 -> 0.8 | 84.1 -> 92.6 |
| lone | FLASH | 2 -> **23** | 2,688 -> 72 | 1 -> 0 | 2 -> 0 | 38.3 -> 34.7 s | 6.5 -> 1.0 | 70.6 -> 91.1 |
| lone | RAPIER | 1 -> **21** | 3,295 -> 368 | 6 -> 0 | 2 -> 0 | 34.7 -> 31.2 s | 10.5 -> 1.9 | 55.9 -> 87.4 |
| lone | PHANTOM | 0 -> **19** | 4,475 -> 716 | 7 -> 1 | 4 -> 1 | 32.5 -> 28.3 s | 13.8 -> 2.2 | 34.4 -> 84.2 |
| field (7 craft) | all | 85 -> **151** of 672 | 113,203 -> 39,804 | 60 -> 41 | 101 -> **28** | 2.3-4.5 s faster per class | 13.5 -> 8.6 | 46.7 -> 62.1 |

Lone totals: clean 7 -> **84 of 96**, contact 11,790 -> 1,231, respawns
14 -> 1, destroyed 8 -> 1. Of the twelve lone rows still not clean, nine are
layouts whose plan did not verify (below) and so drive the corner model; the
other three touch 1, 6 and 21 ticks (`17_Track` VENOM, `09_Track` PHANTOM,
`25_Track` PHANTOM). `ai_clean_lap_gate` went `Eliminated` 11 -> 1 and
contact 8,828 -> 1,243 over its 48 rows; `10_Track` FLASH is the one row that
laps slower, 34.2 -> 36.0 s, trading 66 contact ticks for none. The
parked-player Eliminator finishes 24 of 24 seeds (that example no longer exists; the head-to-head board below reruns it)
(147 s before; 33-196 s, median 139.0 s, with the traffic rule below; the
original's own is 85 s, and the gap is still the AI not cheating). No original lap times or AI lap times are documented anywhere in
this tree to compare the solo laps against; the Eliminator's 85 s is the only
original timing there is.

### What a build does not drive twice (2026-11-11)

A build drives the same craft from the same grid pose many times: the brake
calibration's run-up, each learning pass, the verification after it, and all
of that again for the trough search and the hardening. Verification laps
were half of a build's physics steps (Pulse `07_Track` RAPIER: 166,665 of
328,295; 2048 `altima`: 121,912 of 218,704).

A tick of any of those runs is a pure function of the run's state and of the
throttle and brake the plan asks for, and every run starts in the same state.
So a later run repeats an earlier one tick for tick for as long as its plan
asks the same at every tick and answers every failure the same way. Each run
now keeps a record (`crates/ai/src/plan/driven.rs`): per tick what the plan
was asked with (line index, forward speed, airborne), what it answered, and
what the tick did; plus the run's state every 15 ticks, the checkpoints a
learning pass already kept. The next run asks its own plan again at each
recorded tick, which costs no physics, reads back the stretch that agrees,
and drives on from the last checkpoint inside it.

- **A verification after a learning pass** reads back the pass's surviving
  run up to the first tick the finished plan asks differently, usually where
  a lowering on the second lap moved a target the first lap had read. A
  failure the pass drove through (a forgiven wall) or answered with a rescue
  is one a verification answers the same way, so the read-back goes through
  it.
- **A learning pass after a failed verification**, and an adaptation's first
  pass, read back the verification up to its first failure, with its
  checkpoints and its trace.
- **The first pass of a search** reads back the calibration's full-throttle
  run-up, and **the trough search** takes the whole-window search's
  calibration instead of measuring it again.

The steps a read-back tick would have cost are added to the report as if
driven, so step budgets fall where they fell and every plan, report and step
count is unchanged. Three checks hold that:

1. `oag_ai::plan::Course::drive_again` drives every run in full. The plans
   learned both ways are asserted equal in `oag-ai`
   (`reading_a_run_back_learns_the_plan_driving_it_again_does`) and, for whole
   fields, on Pulse `07_Track` and 2048 `altima`
   (`crates/raceplay/src/tests/speed_plan_overlap.rs`).
2. A rescued tick on a checkpoint tick leaves two checkpoints, before and
   after the rescue, and a rewind can land on the first. No field measured
   does it, so `a_rewind_onto_the_mark_before_a_rescue_is_not_read_back_as_rescued`
   builds the case by hand.
3. The whole of what a race learns (every plan, report and step count) printed
   before and after the change is byte-identical on five fields; numbers in
   [`workspace-layout.md`](../architecture/workspace-layout.md), "What the
   second `speed-plan` pass measured".

Physics steps driven fell 23 % on `07_Track` RAPIER and 28 % on `altima`
RAPIER, process CPU 15 % and 18 %. **2048 and Omega**: the plan is this
project's own and reads no title data, so there is nothing to port; the
measurement above covers a 2048 field, and Omega races learn through the same
code.

### Plans that do not verify

**Since 2026-11-11 (lane `ace-walls`) all 96 verify**, each under every
perturbation offset tried: see [the next section](#a-road-under-the-line-is-a-failure-2026-11-11).
With the body damping (2026-11-12) one row fails one offset of the 17, `01_Track` PHANTOM at
`-3.5e-4`, measured on the tree before and after the long-landing answer below alike.
What follows is the set as it stood before.

`crates/raceplay/tests/speed_plan_ground_truth.rs` pins the exact set, at the
title-default team: **91 of 96** layout-class plans verify clean (87 until
`05_Track` forward's four did, [below](#de-konstruct-black-the-first-jump-is-a-magstrip)).
Not: `06_Track` VENOM and RAPIER
(the corner after the gap at 1196-1200), `14_Track` PHANTOM and `29_Track`
RAPIER and PHANTOM (rescued, in the air or off the line, at 1247 and
2402-2441 with every ceiling tried). By team: Feisar (`Turning` 1.80) 89,
Assegai 87, Piranha (1.30) 83 of 96. Since 2026-10-20 the test asserts only `29_Track` PHANTOM as not clean
and prints `06_Track` VENOM (clean under 3 of the nine perturbation offsets) and RAPIER (8 of
9, from 0 of 9 before the hover escape off a wall,
[airborne-ground-truth.md](../physics/airborne-ground-truth.md#the-1595-crest-residual-is-a-hover-escape-off-a-wall-2026-10-20-pulse-air-pitch))
and `29_Track` RAPIER (8 of 9) without a verdict.

#### 06_Track RAPIER with the body damping (2026-11-12)

When Pulse began to fly its body damping ([body-damping.md](../physics/body-damping.md)),
`06_Track` RAPIER left the clean set: its plan verified on 2 of the 5 gate builds. Across all 17
scales of `perturb::BOUND_OFFSETS` and `perturb::HELD_OUT`, **15 of 17 clean undamped against 11
of 17 damped**. Each failing verification met the walls at samples 1232-1242, after the gap at
1196-1200, and those walls stayed in the plan's `unresolved` list in clean builds both ways.

**What the failing builds did (lane `speed-plan-06-rapier`).** The verification's flying lap
from sample 1185 to 1245, one build per offset, unperturbed scale, damped:

| | clean build (offset `2e-3`) | failing build (offset `0`) |
| --- | --- | --- |
| run-up 1185-1195 | not held, ceiling 41.6 at 1189-1195 | **held** from 1104-1159 to 1196, no ceiling |
| speed at the lip (1195) | 38-41 u/s | 76 u/s |
| landing | sample 1214, nose down (pitch -0.73), 18 u/s after it | sample 1225 at 102 u/s |
| offset across the line at 1225 (corridor right bound 0.0) | +3.1 | +3.0, then +6.3 to +6.9 by 1232-1244 |
| ceilings 1225-1233 | 65-68 | 16 (the floor), braking from 80 |
| walls | none | 1236-1244, every tick |

The run-up is held (`SpeedPlan::hold_run_up`, `crates/ai/src/plan.rs`) because a learning pass
falls short into the gap after braking on it: every such fall in the 17 builds took off at
34-37.5 u/s. (The whole-window search also holds 1155-1212 off a stall in the pit whose
"takeoff" it reads at 3.3 u/s inside the gap: a misattribution, left as it is.) A held sample has no ceiling, so the hold turned "too slow at the lip" into full
throttle, and the craft took off at 72-89 u/s. Lowering after the landing could not help (the
craft is braking from 80 into a ceiling of 16 within ten samples), and the lowering skips held
samples, so the site ran out of tries and was forgiven. Whether a build failed turned on how
long a run-up the hold had covered: 45 ticks (1188/1192-1196) verified, 90 ticks back to
1104-1159 mostly did not.

**The answer: a long landing slows the held run-up** (`crates/ai/src/plan/landing.rs`,
**chosen, not measured**). A wall on the ground, or after a hop shorter than `FELL_SECONDS`,
whose trace holds a flight in the last 45 ticks that crossed a gap the line crosses and took
off from a run-up with a held sample in it, is `Cause::LandedLong`. It lowers each held
sample of that run-up once, to 0.96 of the slowest the craft did there (or of its ceiling if
lower), and keeps the hold, so a corner after the landing still does not brake through the
run-up. A fall short off a held sample with a ceiling raises that ceiling by the same step,
so the two causes meet in the window between short (at most 37.5) and long (about 72 and up).
The step is flat, not `lower`'s steepening one, and is taken once per sample per failure: the
lip sample holds about twelve ticks of the run, and a per-tick step took its ceiling from 52
to 30 in one failure, so the standing lap fell short (2 of 17 builds until that was fixed).

| `06_Track` RAPIER, damped | before | after |
| --- | --- | --- |
| offsets clean, one build each (unperturbed scale) | 11 of 17 | **17 of 17** |
| offsets clean, majority of the five gate scales | 12 of 17 | **17 of 17** |
| builds clean, 17 offsets x 5 gate scales | 54 of 85 | **85 of 85** |
| unperturbed build: verify failures, unresolved | 22, `[(1234, Wall), (1232, Wall)]` | 0, `[(1241, Wall), (1242, Wall)]` |
| unperturbed build: flying lap, ticks | 1,705 | 1,703 |

The learning pass still gives up on a wall at 1233-1245 in 7 of the 17 unperturbed builds (it
spends the site's tries on the post-landing lowerings first, then on the run-up), and their
verification is clean anyway: the forgiven site is listed, the plan verifies. All eight slices
run under each of the 17 offsets on main and after (`OAG_PERTURB`, the loop under "The five Pulse rows" below, all eight slices): only
`06_Track` RAPIER, FLASH and VENOM print a different first build at any offset, and every other
row prints the same steps, lap, unresolved list and tight count at every offset. FLASH went from
83 to 85 of 85 builds clean, VENOM stayed 85 of 85. One row is unclean at one offset both before
and after: `01_Track` PHANTOM at `-3.5e-4` (builds `[true, true, false, false, false]`, the same
plan both ways), so the pin's "every offset" holds for 95 rows. The AI determinism references did
not move,
`ai_dekonstruct_symptoms_ground_truth` printed the same lines, and the lone-craft gate stayed
all twelve clean (`06_Track` 35.3 s to 35.0 s). **2048 and Omega**: the plan is this project's
own and reads no title data, so the change runs on every title's plans. Where it fires there
was not traced (only the eight Pulse slices were); the two pins that build them,
`the_2048_square_ring_plan_brakes_for_the_corner_it_ran_wide_of` and its Omega twin, still pass.

Reproduce: one build per offset, as `speed_plan_ground_truth::slice` builds it but with
`perturb::apply_at(&mut setup, 0.0, offset)` over the 17 offsets, and `probe::verify` for the
rows; or the gate sweep below with `OAG_PERTURB`.

### A road under the line is a failure (2026-11-11)

Lane `ace-walls`. Three changes to what a learning pass counts and how it
answers, all in `crates/ai/src/plan.rs`, all **chosen, not measured** (the plan
is this project's own). They close the five Pulse rows above and 2048's and
Omega's `square`.

1. **`Failure::Beneath`.** A craft on the ground further under its line point
   than the race's own beneath rescue (`oag_race::recovery::BENEATH_LINE`, 15
   units along the sample's up, never on an unsupported sample) for that
   rescue's dwell (`RESCUE_TICKS`, 90 ticks) fails the plan, **if it left the
   line's corridor to get there**: it was outside the corridor when it was
   last on the road, or at any tick of the flight since. The race passes both
   numbers (`Course::beneath`, `Course::beneath_ticks`).
2. **`Cause::LeftTheRoad`.** That failure lowers the ceilings over the
   lookback before the flight that took the craft there, not over the last
   45 ticks, which it spent on the road it found. Where the line itself
   crosses a gap in that flight (a takeoff run-up or an unsupported sample)
   the old jump answers apply: hold the run-up if the plan braked on it, put
   the craft back if it was at full throttle. And for every failure, a run-up
   is held only where the line crosses a gap.
3. **The trace keeps the road a craft left.** A learning pass's trace was the
   last 135 to 270 ticks. A craft the race rescues four seconds into a fall
   had no grounded tick left in it, so the lowering found nothing to lower.
   It now never drops the last 45 ticks the craft spent on its road, however
   long it has been in the air or under the line since.

#### 2048 and Omega `square`, before and after

Re-measured on main after the craft-law change of 2026-11-11 (inertia mass
1.0, body-local wall point rate) and before any change here: the picture of
[2026-10-31](#2048-square-the-ring-plan-never-sees-the-corner-it-runs-wide-at)
held. 2048, FLASH, the verification's flying lap, reference hull, seed 1
(`route_verify_probe` with `OAG_ROUTE_PROBE_RING=1`):

| | before | after |
| --- | --- | --- |
| speed through ring 577-641 | 153-156 u/s, no ceiling | 137-141 u/s, ceilings 139-150 |
| offset across the line (right bound 5.7-8.1) | 3.8 growing to 14.9 at sample 639, then off the edge | peaks at 12.8 at sample 637, on the road |
| flight | from sample 639, lands 20-22 units under the line | none |
| ticks on the ground 15+ under the line | 594 of the next 597 | 0 |
| wall-contact ticks at 1592-1671 | 544 | 0 |
| flying lap | 3,505 ticks | 2,970 ticks |

The craft is still up to 5 units past the corridor's right bound through the
corner (the driver's steering reaches -0.7 to -0.9 there, not full lock); it
stays on the road.

Ring plans, both titles, four classes, verification failures (wall ticks,
plus rescues) and flying lap in ticks:

| | VENOM | FLASH | RAPIER | PHANTOM |
| --- | --- | --- | --- | --- |
| 2048 before | 12, 3,687 | 544, 3,505 | 540, 3,212 | 558, 3,002 |
| 2048 after | 0, 3,707 | 0, 2,970 | 0, 2,648 | 0, 2,427 |
| Omega before | 4, 3,600 | 4, 3,198 | 342 + 1 rescue, no lap | 353 + 1 rescue, no lap |
| Omega after | 0, 3,616 | 0, 3,209 | 0, 2,795 | 0, 2,505 |

VENOM's scrape at 3388-3391 went with changes 2 and 3 (it was still there
with change 1 alone; which of the two is not separated). **2048 and Omega: ported.** One rule, both measured, each
pinned: `the_2048_square_ring_plan_brakes_for_the_corner_it_ran_wide_of` and
`the_omega_square_ring_plan_brakes_for_the_corner_it_ran_wide_of`
(`speed_plan_ground_truth.rs`, PHANTOM, the majority of the five gate scales).

#### The five Pulse rows

`29_Track` PHANTOM was the one row no build verified. Its flying lap takes
the left-hander at samples 2180-2250 at 200 u/s after a dip, drifts from 8.8
units left of the line to 16 right of it against a right bound of 11, leaves
the road at 2252 and falls 530 units; the race's airborne rescue fires 238
ticks later, at 2433. The trace held 135 to 270 ticks, so by then it often
held no tick of the road, the lowering moved nothing and the site ran out of
tries (change 3). `14_Track` PHANTOM
(1327) and `29_Track` RAPIER (2405) are the same rescue, reached on fewer
builds.

Each row built 85 times: the five gate scales under each of the nine
`perturb::BOUND_OFFSETS` and the eight `perturb::HELD_OUT` (`OAG_PERTURB`).
Builds that verified clean, and offsets whose majority did:

| row | before, builds | before, offsets | after, builds | after, offsets |
| --- | --- | --- | --- | --- |
| `06_Track` VENOM | 29 of 85 | 3 of 17 | 79 of 85 | 17 of 17 |
| `06_Track` RAPIER | 59 | 15 | 74 | 17 |
| `14_Track` PHANTOM | 73 | 17 | 85 | 17 |
| `29_Track` RAPIER | 61 | 15 | 85 | 17 |
| `29_Track` PHANTOM | 0 | 0 | 85 | 17 |

The other 91 rows print the same steps, lap and tight samples as before, and
no row's majority is unclean under any of the 17 offsets. So the pin's
`NOT_CLEAN` is empty and its unsettled list is gone. `06_Track`'s gap landing
(1229-1237) is still what its 6 and 11 unclean builds fail on; since 2026-11-12 the landing has
its own answer ([above](#06_track-rapier-with-the-body-damping-2026-11-12)).

```sh
for o in 0 2e-3 -2e-5 3e-6 -5e-4 5e-5 -3e-6 7e-4 -7e-6 \
         1.5e-3 -1.5e-5 2.5e-6 -3.5e-4 4.5e-5 -4.5e-6 9e-4 -9e-6; do
  OAG_PERTURB=$o OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay \
    --run-ignored all --success-output final --no-fail-fast \
    -E 'test(speed_plan_ground_truth::speed_plan_)'
done
```

#### What was tried and not kept

- **Change 1 with no dwell and no corridor test** (fail on the first tick
  under the line). `square` verified, and 2048's `arena` (all four classes, at
  4555) and `sol` (three classes, at 4422) stopped verifying. `sol`'s line
  crosses a dip a craft climbs out of in under 90 ticks. `arena`'s line runs
  over a deck from sample 4560 to 4790 and the craft drive the road 21 units
  under it, centred in a corridor 12 units either side; that road comes back
  up to the line by itself
  ([what is there](#the-races-beneath-rescue-asks-the-same-2026-11-16)).
- **The dwell alone.** `sol` verified again, `arena` did not: 250 samples is
  longer than 90 ticks at any speed a plan drives.
- **The corridor test on the last tick before the craft is under the line.**
  At PHANTOM the flight off `square`'s corner carries the craft over samples
  whose corridor it is inside: 2048's player hull verified on 3 of 5 scales
  and Omega's on 1 of 5. Kept through the flight, 5 of 5 on both.
- **A longer trace for everything** (360 to 720 ticks). `29_Track` and
  `14_Track` came out as above, and `06_Track` VENOM fell from 29 to 17 clean
  builds of 85 (RAPIER 59 to 55). A hypothesis for why, not checked: a longer
  trace also completes the run-up a hold is judged on, and a held run-up is
  the wrong answer to `06_Track`'s gap, which clears at about 60 u/s and
  lands in the wall at 1238 from 90.
- **The gap rule of change 2 alone** moved no Pulse row.

#### No layout got worse

`route_verify_probe`, seed 1, four classes, before and after:

| census | rows | clean before | clean after | got worse |
| --- | --- | --- | --- | --- |
| ring plans (every Pulse layout, Omega's and 2048's circuits) | 172 | 162 | 171 | 0 |
| route plans (every forked circuit) | 184 | 142 | 159 | 0 |

The ring row still unclean is 2048 `sol` FLASH, unchanged
([the gap at 3553-3620](#floors-in-the-speed-plan-2026-10-11)). Of the ring
rows, 157 are identical; besides `square` and the five Pulse rows, 2048
`cathedral` PHANTOM learns a different clean plan (flying lap 2,435 to 2,398
ticks). `OAG_ROUTE_PROBE_RING` now also probes every Pulse layout by catalogue
id (`OAG_ROUTE_BOARD_ONLY=pulse-id/29_Track`).

**The race's own beneath rescue fired on 2048 `arena`.** It was found on the
way and fixed [below](#the-races-beneath-rescue-asks-the-same-2026-11-16).

#### The race's beneath rescue asks the same (2026-11-16)

Lane `arena-rescue`. `RaceSim::beneath_too_long` (`crates/raceplay/src/respawn.rs`)
now counts a craft under its line only if it **left the line's corridor to get
there**. That is the plan's own latch, shared as `oag_ai::Line::outside_the_corridor`:
the craft was outside the corridor when it was last on the ground and not
beneath the line, or at any tick of the flight since. It is kept per slot as
`RaceSim::beneath_wide`, which is hashed and cleared on every reseat. **Chosen,
not measured**: the original has no beneath rescue, and its distance trigger
does not reach 21 units.

**What `arena` actually is.** The earlier reading said the line "runs 21 units
over a flat road". It does not. A cast down from the line point at ring samples
4560-4790 meets four things, all the full width of the corridor:

- an upward floor 4 units down, the deck the line runs on;
- a downward-facing `Wall` surface 13 down, the deck's underside;
- the lower road 25 down;
- at 4560-4580, a ceiling 14 up.

At 4520 the road dives (normal 0.6 along up), at 4530 the floor is 32 down,
and at 4800 a ramp (normal 0.4) brings the lower road back up to the line by
4810. So the line jumps a gap onto a deck. Every craft follows the dive
instead, drives the lower road under the deck inside the corridor, and
rejoins. The samples are supported because the deck is there.

**Candidate rejected: measuring depth against the surface under the line
point.** The surface under the line point is the deck, and a craft on the
lower road is 21 under it. That rule would fire exactly as before.

**With the trigger off, nothing else catches the field there.** Fields of
seven, seed 1, Ace, every class, on 2048 and Omega: no Distance, Stalled, Cage,
Airborne or Reset respawn. Every craft not wrecked finishes. So the lower road
is a road, not a pit.

Census (`arena_beneath_ground_truth::beneath_census_all_titles`, `OAG_SWEEP`,
`OAG_TITLE`, `OAG_SWEEP_CLASS`): every Pulse layout, 2048's ten circuits and
Omega's ten `environments2048` circuits, four classes, field of seven, seed 1.
Before the change it recorded every respawn by cause, line index and tick, and
for each `Beneath` respawn the latch the new rule would have read:

| | `Beneath` respawns | had left the corridor |
| --- | --- | --- |
| 2048 and Omega `arena` | 134 | 0 |
| everywhere else (Pulse `05_Track`, `23_Track`; 2048 and Omega `square`, `park`) | 83 | 83 |

The test "outside the corridor on the tick before" would not do: 2048 and
Omega `square`'s rescues are mostly inside the corridor by then.

After the change, all 168 non-`arena` rows are identical: ticks to the flag,
laps, every respawn (cause, index, tick), and the field's bodies bit for bit.
Only the race hash moves, because the latch enters it. A field of seven at
Ace, `Beneath` respawns per lap (laps 1..n) before, then shields:

| | before, per lap | after | mean shield at each lap's end, before / after | at the end, before / after |
| --- | --- | --- | --- | --- |
| 2048 VENOM (3 laps) | 6, 2, 4 | 0 | 85.7 86.2 93.1 / 104.4 82.1 85.7 | 79.8 / 85.5 |
| 2048 FLASH (4) | 6, 1, 3, 2 | 0 | 87.9 95.5 83.4 83.4 / 96.7 86.4 83.8 83.2 | 68.2 / 70.3 |
| 2048 RAPIER (4) | 6, 2, 4, 2 | 0 | 107.0 88.4 86.7 88.4 / 106.4 91.7 90.1 80.1 | 92.3 / 84.2 |
| 2048 PHANTOM (5) | 5, 1, 4, 2, 2 | 0 | 98.7 73.4 64.5 64.4 76.0 / 101.1 92.9 82.3 86.2 80.4 | 52.0 / 79.5 |
| Omega VENOM (4) | 6, 2, 4, 1 | 0 | 64.3 68.2 64.2 77.7 / 70.5 73.1 56.8 61.6 | 44.4 / 52.8 |
| Omega FLASH (4) | 6, 2, 4, 2 | 0 | 83.6 75.1 76.5 75.1 / 84.7 75.7 66.0 52.1 | 76.4 / 44.7 |
| Omega RAPIER (5) | 6, 2, 4, 2, 3 | 0 | 79.4 73.0 78.3 71.4 68.5 / 80.5 88.8 80.6 71.4 73.3 | 69.3 / 70.8 |
| Omega PHANTOM (5) | 5, 2, 3, 2, 3 | 0 | 89.5 89.5 83.1 75.4 72.4 / 89.4 78.9 77.9 70.9 73.8 | 72.3 / 73.6 |

Craft that did not finish after the change were wrecked, not stuck: one each
in 2048 FLASH and Omega FLASH and VENOM. Pinned by
`arena_beneath_ground_truth`: eight `arena` rows assert zero `Beneath`, and
Pulse `05_Track` FLASH still has its two pit rescues (339 and 349). The unit
pair is `an_opponent_on_the_ground_well_below_its_line_is_lost_after_the_dwell`
and `an_opponent_under_its_line_inside_the_corridor_all_along_is_not_lost`.
**2048 and Omega: ported**, one rule, both measured.

**A push over the edge is not a way to another road (2026-12-25).** The latch alone was not
enough: on Omega `arena` at FLASH, once its 2048 circuits read their own weapon tables, one craft
was more than `WIDE_MARGIN` outside the corridor for a moment on the dive (slot 5, lap 1), came back
inside it, drove the lower road at 140 units/s and was put back at sample 4675. With the rescue
off it is back at the line at sample 4797, 160 ticks after it went under.

Neither "inside the corridor again" nor speed tells this craft from a lost one: on Outpost 7
reversed (`23_Track`) three craft were inside the corridor at 124 to 140 units/s when their
rescue was due, on a road that ends at a wall at samples 715-717. What differs is where the
road goes. So when the dwell is over and the craft is inside its corridor,
`RaceSim::road_leads_back` (`crates/raceplay/src/way_back.rs`) follows the road under it along
the line. If the road comes back up to the line within 600 units, with no gap, no wall and no
`Reset` surface on the way, the craft is left to race and the dwell starts again. A craft
outside its corridor is put back as before. **Chosen, not measured**, like the rescue itself,
and its lengths too; `arena`'s lower road is 365 units long.

Measured, our driver:

| | what was asked | answer |
| --- | --- | --- |
| 2048 and Omega `arena`, VENOM and PHANTOM, latch ignored so that every pass asks | 115 passes, all inside the corridor | 115 lead back |
| Outpost 7 and its reverse, same runs | 3 craft inside the corridor | 3 end at the wall |
| Outpost 7 and its reverse, same runs | 5 craft outside the corridor | put back as before |

`beneath_census_all_titles` (Pulse, 2048 and Omega, four classes, 176 rows) is identical before
and after, race hashes included. It holds only one `Beneath` rescue now (`23_Track` PHANTOM), so a
second sweep with more fields covers the circuits that have had pits: Pulse on PSP and PS2
`05_Track`, `07_Track` and `23_Track`, 2048 and Omega `square`, `park` and `arena`, 1,800 craft.
All 215 put-backs are identical, 7 of them `Beneath`. `square` and `park` had one there
between them (Omega `park`), so on those two the rule rests on where the road goes: swept
along the line's middle, no road under `park` leads back, and under `square` only samples
2403-2444 do.

Pinned by `the_omega_arena_field_is_not_rescued_from_its_own_road_at_flash` and by
`tests::way_back`, which asks at one measured place on Outpost 7 reversed (lost) and on
`arena` (not lost). A craft that stops on a road that leads back is the pinned rescue's.
**2048 and Omega: ported**, one rule, asked on both.

Still open: the field never takes the line's jump onto the deck at 4520-4560.
It follows the road's dive instead (a driver or plan matter, not the
rescue's).

### The climb from the grid (2026-12-08)

Lane `ai-learner`. One rule, in `crates/ai/src/plan/launch.rs`, **chosen, not measured** (the
plan is this project's own), for `Failure::Wall` only. A second, for a graze, was built,
measured and not adopted (below).

**What was wrong.** A learning pass answers a wall by lowering the ceilings over the last 45
grounded ticks to 0.96 of the speed the craft did at each (`SpeedPlan::lower`). On the
website's disc-less figure-eight the grid stood at a lobe's tip, so the front rows stood aimed
off the curve and met the outer wall 45 ticks in, at 68.7 u/s (line sample 144). The lookback
held the climb from rest, and each sample's ceiling came down to 0.96 of its launch speed: to
the floor (16 u/s) near the grid. Every flying lap braked to 12-24 u/s there. That wall is the
grid's geometry, which a player meets too, not a corner taken too fast.

**The rule.** A run is **on its climb** while it is on the standing lap, the plan has asked
for full throttle on every tick since the grid, and no rescue has put it back
(`launch::Climb`). The learning pass and the verification both keep it tick by tick.

- **What it does.** A wall met on the climb inside one `SITE` (24 samples) of the grid lowers
  nothing, and a verification does not count it as a failure. The learning pass drives through
  it, as it does a site it has given up on. The flying lap, arriving at racing speed, decides
  whether the spot needs a ceiling.
- **Why `SITE`.** It is the learner's own unit for one place on the line, so the rule adds no
  number of its own. It is in samples, so it reaches further on a coarse line: about 400 units
  on the fixture oval, 55 on a Pulse circuit.
- **Route plans.** Contacts are still counted (`verify_contacts`), so a route plan, which needs
  none, stays as strict as before.
- **Rejected first:** "the craft is still at rest inside the 45-tick lookback". It is a time
  window, so it depends on how fast the hull accelerates. The disc-less ship as now fitted met
  the oval's wall 67 ticks in, and that predicate missed it.

**Census.** 16,222 learning failures over the 96 Pulse layout-class plans
(`speed_plan_ground_truth`, all eight slices). 849 come on the climb, the earliest at tick
150, 154 samples from the grid, at 174 u/s. None comes within 24 samples of a grid, so the rule
never fires on Pulse. "On the climb" alone would have caught those 849.

**Before and after.**

- **Fixture oval**
  (`track_race::a_craft_gridded_into_the_wall_learns_no_ceiling_from_its_launch`). Slot 1
  stands on the line at sample 40, turned 75 degrees towards the outer wall, and meets it a
  sample on at about 43 u/s.
  - Before: samples 40-41 got the floor ceiling, and the flying lap took 2,176-2,178 ticks,
    against 1,804 for the straight grid.
  - After: no ceiling is learned, the plan verifies and the race follows it, and the lap is
    1,803-1,804 ticks.
- **Pulse.** Before and after are byte-identical on the following, with every determinism
  reference passing:
  - `race_ground_truth`'s lone-craft gate: all twelve clean, the same lap times;
  - `speed_plan_ground_truth`, every row, plus 2048's and Omega's `square`;
  - `ai_clean_lap_gate`'s `06_Track` rows;
  - `ai_dekonstruct_*`;
  - `opponent_weapons_ground_truth`;
  - every TSV of the Ace `ai_speed_plan_sweep` (release, lone, field of 7 and player).

**2048 and Omega.** The plan reads no title data, so the rule runs on every title's plans:
checked, applies. The `square` pins print identically.

#### One wall steps a sample once per tick: measured, not adopted

The site also showed one touch at 165.6 u/s on the standing lap (sample 101) moving 45
ceilings to 127-138, and the flying laps dipping to 105-115 mid-corner. `Report::lowerings`
counts samples moved, so those 45 come from one failure, not 45.

The mechanism is `lower` stepping once per tick of the lookback. A sample the craft spends `k`
ticks on comes down by 0.96 to the `k`th power in one failure. Pulse's line is about 2.3 units
between samples, about a tick's travel at racing speed. The site's and the fixture oval's
(16.8 units) are coarser, so `k` is several there.
`plan::tests::a_wall_on_the_climb_lowers_each_sample_once` proves it: the test stadium thinned
to 15 units, with a wall pinch met 28 samples out at 197 u/s, four to five ticks to a sample.
There, sample 19 came down from 192.1 to 157.2 in one failure, where one step is 184.4. The
test is `#[ignore]`d; run it with `OAG_REVIEW_FINDINGS=1`.

Stepping each sample once, from the slowest the craft did there (what `slow_held_run_up`
already does for a held run-up), made Pulse worse in both scopes tried:

- **For every wall** (Ace sweep, release): lone rows clean 76 -> 73 and field rows 132 -> 113.
  Best laps got 0.1-0.3 s slower in every class but lone PHANTOM, and
  `race_ground_truth`'s `07_Track` lone lap went 49.0 -> 54.5 s. The per-tick compounding is
  what brings a slow hairpin down inside `MAX_TRIES`.
- **On the climb only**:
  - the sweep moved 53 of 936 rows on four layout-classes, slightly better on balance;
  - `ai_clean_lap_gate`'s `06_Track` FLASH went from a zero-contact row to a median of 16
    contact ticks over its five runs (202, 0, 0, 192, 16 against a tolerance of 10).

Not adopted, so the defect is open.

### What it costs

One `oag_physics::step` for one craft against real collision is 21-25 us in
release on a loaded machine, the driver 1.3-2.6 us
(`examples/physics_step_cost.rs`). A plan is 7,000-130,000 steps: **0.1-2.0 s
per layout, median 0.18 s, mean 0.31 s** in release (what `just play` runs;
the dev profile builds the simulation crates at opt-level 2 and measures the
same), the slow ones being exactly the plans that do not verify and are then
thrown away. `05_Track` forward's four took over a second each (about 130,000
steps) until they verified; they take 9,700-29,000 steps now. Not cached: a race
start pays it once. The short-horizon rollout idea (8 craft x 9 candidates x 90
ticks = 6,480 steps) would cost about 150-175 ms per full-field replan, nine
to ten ticks' worth.

### Still open

- ~~The five unverified plans.~~ All 96 verify
  ([2026-11-11](#a-road-under-the-line-is-a-failure-2026-11-11)).
- A reset-volume respawn loop seen once in the field: `29_Track` VENOM, one
  craft put back at sample 45 every 46 ticks, 61 times - the rescue pose
  lands in a reset volume. Race rules, not the plan.
- The plan is built for slot 1's handling and grid pose; a field of mixed
  teams would need one per handling.
- Lap 1 is learned from a standing start the race also has, but not with the
  race's countdown launch boost.
- **de Konstruct Black's first jump is a plan test case now**: Black is
  `05_Track` forward, its plans verify at all four classes
  ([below](#de-konstruct-black-the-first-jump-is-a-magstrip)), and
  `ai_dekonstruct_symptoms_ground_truth` measures the lone Ace and the field on
  both layouts against them.
- The cross-platform gate for the plan is
  `crates/ai/tests/determinism.rs::the_speed_plan_matches_the_committed_reference`,
  on the probe's invented circuit; a disc-backed plan is pinned only as
  verified-or-not (`speed_plan_ground_truth.rs`), not bit for bit.

### Written-out plans and the difficulty (2026-12-24)

A port keeps learned plans as bytes (`oag_raceplay`'s `speed_plan/baked.rs`, the
`baked-plans` feature). The difficulty reaches the grid through the shield pool
alone (`skill_level`), and the learning comes nowhere near emptying it, so the
stamp that ties the bytes to a race leaves the pools out and one file serves every
rung.

Evidence, Pulse (PSP, EU): plans exported for `01_Track` to `40_Track` (the 12
that load) at all four classes, Assegai and Feisar, weapons on, at `novice` and
`elite` are equal byte for byte after the stamp (96 of 96). On `16_Track` and
`05_Track` all four rungs under both drivers give equal bytes. Checked by
`speed_plan_ground_truth::plans_written_out_are_taken_at_every_difficulty`
(`07_Track`, a forked circuit). Confidence 90: the sweep is one title and not the
reversed layouts, and a later planner that reads the pool would break it, which the
test catches on its circuit.

The bytes are read from a file, so the import refuses a plan whose tables are not
all one length (`SpeedPlan::is_consistent`) and a reference hull the grid does not
have.

### Floors in the speed plan (2026-10-11)

Opened on a report from play: *on certain tracks it slows down a
lot, making it super easy for a human player*, on every title.

**The measurement.** `crates/game/tests/ai_speed_plan_sweep.rs` runs every
layout of a title (`OAG_SWEEP_TITLE`: Pulse, Pure, HD, 2048, Omega) at one
level (`OAG_SWEEP_LEVEL`) as a lone opponent, a field of seven, and a field
with slot 0 on the autopilot. It prints each craft's laps, wall contact and
shield, and with `OAG_SWEEP_PROFILE` it prints where each lap spends its
time by line-index bin. `campaign_reference_laps` prints the original's own
reference: every campaign Speed Lap gold. That is a human target with pads,
not the original's AI, and HD's are the `DATA02` grids, equal to the hard rung.

**What it found.**

- **Traffic is not where the time goes.** At VENOM the Elite field's median
  flying lap is within 8 % of a lone Ace on every Pulse layout (8.4 % with a
  player in the race), within 6.6 % on HD and 10.2 % on Pure; 2048's Ace field
  is within 3.4 %. Most of Pulse's worst gap is the level itself: alone, an
  Elite is 7.5 % slower than an Ace on `07_Track`.
- **A lone Ace is far off gold on a handful of layouts, and close on the
  rest.** Most rows are within 0-8 % of gold. The far rows are Pulse
  `06_Track` (+43 % VENOM, +61 % RAPIER, both on the corner model; RAPIER
  is +20 % since 2026-10-12, on the hardened trough plan), `07_Track`
  (+19 % VENOM, +29 % PHANTOM), `23_Track` (+20 % FLASH) and `13_Track`
  (+24 % RAPIER), and HD `04`, `06` and `07` (+17-51 %).
- **On the plan-driven rows the crawl was the plan's own floor.** The plan
  held single samples at exactly 16 u/s (`STALL_SPEED * 4`), and the craft
  crawled through at 9-12 u/s for 1.2-1.8 s a lap: Pulse `07_Track` samples
  2140-2147 and 2370, `23_Track` 1856 and 2080, HD `04_Track` PHANTOM 2307 and
  `07_Track` PHANTOM 502. `plan_floor_report` lists them.

**Why, measured with temporary instrumentation in `SpeedPlan::lower`.** Two
search artefacts.

1. **The failing tick seeded a ceiling.** Its forward speed is what the wall
   left: sample 2140 read 0.0 straight after 136.
2. **Failures on the way out of a slow corner kept lowering the corner.** At
   low speed, 45 ticks reach back over few samples. A failure 40 samples on, at
   150 u/s, lowered 2143-2147 again from the 16-36 u/s the craft was
   accelerating through, until they sat at the floor.

**The change** (`crates/ai/src/plan/lower.rs`, `SpeedPlan::build_within`).
`Lowering::FromTrough` skips the failing tick. For its first three tries at a
site, it lowers only from the lookback's slowest point on, when the craft was
going 1.25x faster at the failure. The build runs the old whole-window search
and, only when that verifies clean, this one. **The old plan is kept unless
the trough plan also verifies clean and laps its verification 2 % faster**,
so every other layout gets exactly the plan it had. All of it is **chosen,
not measured**.

**So the floors are gone only where the trough plan wins.** Plans in use that
still hold a ceiling at or under 20 u/s (`plan_floor_report`, Pulse, HD and
Pure, every class):

- Pulse `07_Track` VENOM, samples 2141, 2144-2145 and 2375.
- HD `04_Track` PHANTOM, 2307.
- Pure Citta Nuova VENOM, 1493 (19.99 u/s).

Pulse `06_Track` VENOM and RAPIER and HD `15_Track` PHANTOM have floors too,
but they do not verify and drive the corner model (RAPIER takes a hardened
trough plan since 2026-10-12, see "Where only the trough plan verifies"). Pulse at VENOM forward is
unchanged, so `race_ground_truth`'s twelve circuits read exactly as before.

**What it bought**, lone Ace, Pulse, HD and Pure, every class, 240 rows,
12,000 ticks:

- 28 rows faster, none slower, 34.7 s summed.
- Largest gains: Pulse `13_Track` RAPIER 33.56 to 30.87 s and PHANTOM 32.15
  to 29.70 s; HD `02_Track` PHANTOM 28.60 to 26.07 s; HD `07_Track` PHANTOM
  29.50 to 27.39 s; Pulse `07_Track` FLASH, RAPIER and PHANTOM 1.15-1.37 s;
  `23_Track` FLASH 1.25 s.
- Wall contact 2,156 to 2,178. The rise is mostly HD `14_Track` reversed
  PHANTOM, 64 to 105.
- Respawns 1 and 1.
- A plan build costs a second search wherever the first verifies: median
  steps on Pulse and HD at VENOM go from about 11,500 to 23,093 (maximum
  70,390). A course whose old plan does not verify (2048 `sol` before its floor was loaded, 2026-11-03, and its
  routes) costs exactly what it did. 2048's and Omega's other layouts were not
  timed.
- Every AI ground truth passes with no bound or baseline moved, and
  `race_ground_truth`'s twelve circuits stay clean.

**Measured and not kept:**

- **Taking the faster trough plan on any margin.** It gave 144 rows faster
  and 6 slower, but it moved `21_Track` RAPIER (1.3 % faster) past an
  `ai_dekonstruct_black_ground_truth` bound, and HD `05_Track` VENOM (0.6 %)
  off its zero-contact lone row.
- **Using the trough plan where only it verifies, as it came.** Pulse
  `06_Track` RAPIER laps 38.61 to 29.16 s on it, against 24.0 gold, but the
  `ai_clean_lap_gate` contact row goes 173 to 304. Hardening it fixes that
  row and breaks 2048 `cathedral` PHANTOM; see the next section.
- **An Ace taking the plan whole, with no commitment margin.** Lone: 193
  faster, 12 slower, contact 2,256 to 2,019, and 06 RAPIER clean. But three
  `ai_dekonstruct_black_ground_truth` cells and `02_Track` PHANTOM's
  zero-contact row went red, and it overturns "commitment stays the margin".

**Where only the trough plan verifies (2026-10-12, adopted on the
decision of 2026-10-12).** The aim was Pulse
`06_Track` RAPIER's trough plan *and* an Ace that holds a clean line on it. The
fix below does that and breaks 2048 `cathedral` PHANTOM. It was first left
unadopted for that reason; it was then decided to adopt it and accept
the `cathedral` loss. The code is `crates/ai/src/plan/harden.rs`
(`SpeedPlan::choose`, `harden_or`, `harden`, `MARGIN` = 0.96).

*Why the Ace hits the wall on 06 RAPIER, measured.* A balanced Ace at
commitment 0.938 takes the plan at `sqrt(0.938)` = 0.968. Through samples
650-730 that is 119-131 units/s against the plan lap's 124-137, and the slower
craft holds a line 3-4 units off the plan's at 729 (z 130.2 against 133.8).
There it crosses speed pad 4, which the plan lap misses. The boost (timer
0.25 s, spent by 757) takes it from 132 to 173 units/s, and it reaches the
corner at 779 at 171 against the plan lap's 155, into the wall at 779-815. The
plan's ceilings there read about 300: its own craft never failed there, so
nothing was learned. No sample of that plan is marked tight (within
`clearance::MARGIN` of a wall), and line slack is not the cause: with the
Ace's slack forced to zero it still took the pad and touched 122 ticks.

*The fix that works on 06 RAPIER.* Where only the trough plan verifies, and
the whole-window one failed on walls alone (no rescue), the ring plan
(`SpeedPlan::build`, not a fork route's `build_within`) keeps learning at a
0.96 share of itself until a verification at 0.96 and one at full share both
come back clean. The `ai_clean_lap_gate` row went 2301 to 1728 ticks (38.35 to
28.80 s, gold 24.0) and 173 to 0 contact. The other 47 rows, every Pulse, HD
and Pure sweep row (lone, field and player, both directions, every class)
and the probe circuit's `PLAN_REFERENCE` were bit-identical. In the Pulse
field of seven at RAPIER the mean lap went 37.69 to 29.05 s and summed wall
contact 480 to 107; shield lost per lap rose 5.55 to 5.83 (mean), and end
shield fell 76.4 to 70.3 (mean).

*What it breaks.* 2048 `cathedral` PHANTOM (forward) is also a course where
only the trough plan verifies. It drove the corner model (lone Ace 4 clean
laps, 51.8 s, 125 contact); on the hardened plan the lone Ace is destroyed:
0 laps, 1702 contact. The plan is sound for the plain driver (seed 0: 39.1 s,
7 contact). The Ace barrel-rolls over the 1.6 s jump ending at sample 4481
(shield 133 to 113 at 4412), and the payout takes it from 126 to 231 units/s
in about 25 samples. It then reaches sample 218 on the next lap at 208 units/s,
13 units right of the plain driver's line, hits the wall at 223, and grinds
there at about 1 unit/s with no rescue until destroyed. On the whole-window
plan, forced, the same Ace laps clean (39.8 s, 0 contact), but that plan does
not verify and does not harden either (site 4408 stays unresolved after
109,000 steps). A roll is a random decision of the pilot, so no verification
lap reproduces it. No rule was found that keeps 06 and excludes `cathedral`.

*Re-measured on adoption (2026-10-12, lane `ai-rapier-adopt`)*, on `main` at
`3f9601647` (after the original drivers landed) against the same tree with the
change, `ai_speed_plan_sweep` at Ace, 18,000 ticks:

- Pulse, Pure and HD, every lone slice (every layout, both directions where
  the title has them, every class): one row differs, Pulse `06_Track` RAPIER
  forward, corner model to plan, 38.35 to 28.80 s best lap (Speed Lap gold
  24.00, `campaign_reference_laps`, grid 11 cell `grid11_4_1`), 65 to 0
  contact, shield lost per lap 4.01 to 0.00, end shield 78.94 to 95.00. Every
  other row is byte-identical.
- Pulse field of seven, `06_Track` RAPIER forward: mean lap 37.69 to 29.05 s,
  summed contact 480 to 107, shield lost per lap 5.55 to 5.83 (mean), end
  shield 76.4 to 70.3 (mean). All seven finish before and after.
- 2048, every lone slice: one row differs, `cathedral` PHANTOM forward, corner
  model to plan: 4 clean laps at 51.80 s best, 125 contact, finished, to 0
  laps, 1702 contact, destroyed. Shield lost per lap 21.77 to 20.59 (the plan
  run's figure is over its partial lap), end shield 24.14 to 0.
- 2048 field of seven, `cathedral` PHANTOM forward: destroyed 3 to 5 of 7,
  finished 4 to 2. The two that finish lap at 39.15 and 39.92 s mean against
  45.59-55.66 s before. **This is the accepted loss.**
- Omega: its `cathedral` PHANTOM already drives a verified whole-window plan
  on `main` (lone 40.32 s, 4 contact), so the new path never fires there; lone
  and field rows are byte-identical. Of Omega's eight lone slices, six were
  compared (both RAPIER and PHANTOM directions, FLASH and VENOM reversed), all
  byte-identical; FLASH and VENOM forward were stopped at a 10-minute time
  box under load (the forward slices that finished took about 17 minutes) and
  were not compared. Checked against 2048: **checked, differs** (the same
  layout, but Omega's whole-window plan verifies there and 2048's does not;
  why was not looked into).
- `oag-ai`'s `PLAN_REFERENCE` (the probe circuit) did not move.
- The plan build on 06 RAPIER takes 54,699 steps (`speed_plan_ground_truth`),
  under the ring's 120,000 budget.
- `race_ground_truth`'s twelve circuits (Pulse VENOM) read exactly as before,
  every one a clean lap with 0 respawns.
- The original drivers (`oag_ai::original`, campaign races) never read the
  speed plan. A campaign load still builds it (`RaceSim::field_speed_plan` does
  not ask which driver flies), and every original-driver ground truth passes
  unchanged, `vita_2048_original_ai::the_field_finishes_cathedral` included.

*Tried on the driver first, and not kept*, all on the 48 gate rows against
`main`:

- **A cap at the plan's own verified pace** (least over six samples; the
  verification lap leaves a hole every four or five): 06 RAPIER clean, but four
  PHANTOM rows took 12-36 ticks of new contact at 1.0x, three rows at 1.05x.
  The verified pace is noisy as a ceiling: 15 units/s through 06's gap at
  1211, and 111 under a jump on `05_Track` PHANTOM where the Ace flies at 180.
- **A cap at the fastest the plan went from 60 samples back to 6 ahead**: 06
  RAPIER 1728 ticks, 3 contact, but 37 rows slower (still 431 ticks faster in
  sum). With 2-6 % headroom, 7-9 rows slower; above 1.02x, 06 RAPIER takes
  124-335 contact.
- **The corner model wherever the craft is past that reach** (never below the
  reach, scaled 1.0-1.35): five rows slower by 3-8 ticks every time. Unplanned
  pads are common and mostly a clean win: `10_Track` VENOM gains 29 % off one
  at sample 2056, `02_Track` PHANTOM 13 % at 405. A rule that brakes there
  costs those rows.

All of it is **chosen, not measured**.

**Still open, by how much a player sees it:**

- ~~**2048 `sol`**: the field loops at the gap at ring samples 3553-3620.~~
  Closed 2026-11-17: [a lip on a descent is taken nose up](#a-lip-on-a-descent-is-taken-nose-up-2026-11-17),
  and a field of seven laps at every level on 2048 and Omega. What was known
  before (2026-11-03): `sol` had **no floor** (its `.vex` authors a lone
  `Reset` node, which kept `track_col.col` out of the load,
  [2048-collision.md](../formats/2048-collision.md#which-circuits-read-the-container-2026-11-03));
  with the floor the ring plan verifies, and what was left was the one gap
  after a speed pad at about 3530 and before route 2's split at about 3648, so
  every way round crosses it. Spline flag bit 0 ("lay no crumb") runs from
  line sample 3384 to 3647, so the original's relocation puts a fallen craft
  back at about 3274: the rescue is the original's, the miss was the driver's.
- **Pulse `06_Track` VENOM**, on the corner model, crawls at 15-33 u/s over
  samples 1100-1200. Its gap at 1196 clears near 60 u/s; from 90 u/s the craft
  lands drifting right into the wall at 1238, and too slow it stalls in the
  gap. A landing-aim question.
- **HD `06_Track`** is plan-driven and 19-47 % over gold, with long stretches
  of genuinely low ceilings at samples 300, 700 and 1250-1450. Unexplained.
- **2048 `bridge`** records no flying lap in 12,000 ticks. Unexplained until
  its lap counting is checked; not called a slowdown.
- **Pulse `07_Track` VENOM**'s hairpin exit has a pad that throws a craft from
  40 to 90 u/s into the wall at 2185. Only the old floors clear it, so it keeps
  the old plan.
- **Elite is the default level**, and alone it costs 7.5 % of the Ace's lap on
  `07_Track` and `23_Track` against 1-2 % elsewhere. That is the level's own
  margin applied to the plan's lowest corners.
- **Omega is not measured.** One lone slice did not load its layouts inside
  500 s.
- **Pure has no reference laps**: `campaign_reference_laps` finds no grid at
  Pulse's grid entry names on its disc.

### A lip on a descent is taken nose up (2026-11-17)

**2026-12-04: the rule does not carry 2048's combat craft.** A 2048-era grid now
flies each rival's own hull ([2048-grid-field.md](2048-grid-field.md)), where the
field this section measured had bare ids on the player's `feisar2048\3`. Seven of
one craft each at VENOM, Skilled, 12,000 ticks on 2048's `sol`, craft with a
flying lap (of 7) and respawns:

| Team | `1` combat | `2` agility | `3` speed |
| --- | --- | --- | --- |
| AG_Systems2048 | 2 (37/8/39/6/8/1/4) | 7 | 7 |
| Auricom2048 | 0 (33/34/15/34/34/5/22) | 7 | 6 |
| Feisar2048 | 0 (34/34/30/7/34/18/10) | 7 | 7 |
| Piranha2048 | 0 (5/14/4/2/1/0/5) | 7 | 7 |
| Qirex2048 | 0 (35/38/7/4/13/0/14) | 7 | 6 |

The original's campaign authors combat craft on `sol` (`2050 - Event 6-1` and
`2050 - Event 8`, seven each, at a higher class that was not run here). The
disc-backed field test pins the hulls this section measured;
`sol_ground_truth::combat_craft_clear_the_gap` (`OAG_REVIEW_FINDINGS=1`) is the
open defect.

2026-12-25: the mixed combat field of that test is put back 3/5/7/4/1/7/6 times where it was
44/25/38/1/1/6/41, because a craft that has fallen at one gap three times is put past it
([The third fall at one place](#the-third-fall-at-one-place-2026-12-25)). Every craft gets
round, but one of seven has a flying lap inside the 12,000 ticks: each still misses the gap at 3556
or the one at about 4325 once or twice a lap. The jump itself is not fixed.

Lane `sol-gap`. 2048's and Omega's `sol` cross a gap in the road (ring
samples 3556-3622, 101 units) after a speed pad at about 3530, at the foot of
a descent the line runs down at a slope of -0.7. On main a field of seven at
VENOM looped there at every level: a craft fell about 75 units into the
`.vex`'s reset volume, was put back at about 3270 by the original's
relocation, and fell again 289 ticks later.

All of the rule below is **chosen, not measured**: opponent behaviour is this
project's own, tuned for a good race.

#### What was wrong: the plan was flown on another hull

The earlier reading compared the field with the plan's verification lap "on
the same handling". It is not the same handling. The ring plan is learned on
the most agile hull whose plan verifies (`RaceSim::field_speed_plan`), here slot
7's. Four of the seven opponents (slots 1, 2, 4, 6) fly `feisar2048\3`, a
slower hull whose own plan cannot verify, because it does not clear the gap at
full throttle on the plan's own line. Each distinct hull of the grid, full
throttle from the grid in the plan's own stepping
(`sol_ground_truth::gap_run_up_trace` with `OAG_SOL_HULLS`, before the rule):

| hull (slot) | `<Engine amount>` | cruise at 3500 | at the lip (3561) | at the far side (3620) | |
| --- | --- | --- | --- | --- | --- |
| 1 (and 2, 4, 6) | 0.382 | 123.7 u/s | 172.3 | 182.5, 3.8 under the line, airborne | falls |
| 3 | 0.428 | 130.5 | 178.2 | 188.6, 1.3 under, airborne | lands by 3640 |
| 5 | 0.418 | 129.2 | 175.4 | 187.0, 0.9 under, then 4.6 under | falls |
| 7, the plan's reference | 0.412 | 128.1 | 176.5 | 173.1, on the road | lands |

So speed alone does not decide it: hull 5 is faster than hull 7 at every
sample and falls. And the race steps what the plan steps: the plan's stepping
forked from a racing craft's own state at sample 3300 (`RaceSim::probe_speed_plan`
mid-race) read 124.0 u/s down the descent, tick for tick what the race did.
The "2 to 5 u/s under the verifier" was the hull.

A lone Ace also missed the speed pad outright: it sat 8.4 to 10 units right of
the line down the descent, the pad took craft up to about 7 units off it, and
the craft left the lip at 127 u/s.

#### Air pitch does nothing; ground pitch decides it

Held pitch commands (`steer_y`, positive nose up) in the plan's stepping, per
hull, full throttle:

- **In the air over the gap alone** (samples 3505-3660, airborne ticks only):
  hull 1 is 3.8, 3.8, 3.7, 3.8, 3.8 and 3.7 units under the line at 3621 for
  the trim (0.2), -1, -0.5, 0, +0.5 and +1. The flight is ballistic. This is
  the answer to "which held air pitch over 3553-3620 changes the outcome":
  none, either sign.
- **On the ground before the lip, full nose up**: every hull lands. Hull 1
  leaves at 167.2 u/s against 172.3 (sinking at 102.8 against about 108) and is on
  the road at 3620. Held from sample 3300, 3505, 3530 or 3545, the same.
- **Half deflection** (+0.5 from 3505, or +0.5 and +0.25 from 3300): hull 1
  still falls.
- **Full nose down on the ground**: faster at the lip (175.7 for hull 1) and
  every hull falls, hulls 3 and 7 included.
- **A lateral offset of the aim point** from 3300: 8 left misses the pad; 5
  left and 5 right both leave hull 1 short.

#### The rule

`oag_ai::Line` marks a takeoff run-up (`is_takeoff`, the 75 units before a
gap of 40 samples or more) as **diving** where the road falls at least -0.5
over it, as the world-Y of its direction end to end (`line::DIVING_TAKEOFF`,
`Line::is_diving_takeoff`), and the `RUN_UP_REACH` (450 units) before it as
its approach (`Line::is_diving_approach`). The driver then does three things:

1. **Nose up on the run-up**: on the ground on a diving run-up it holds the
   pitch at full deflection (`driver::PULL_UP`). In the air it holds its trim
   as before.
2. **The plan's line on the approach**: its level's share of its own lateral
   character is none (`planned::plan_slack`), as within reach of a sample the
   plan passed a wall closely. Traffic still hands character back.
3. **The plan whole on the approach**: no level margin on the plan's targets
   and the plan's full pace (`planned::Approach::Diving`), and no lift for a
   rival ahead. A Skilled craft held to 0.96 of the pace, and a Novice braking
   at its 0.55 margin for a ceiling beyond the gap, slowed from 118-120 to 106
   u/s before the pad and left the lip at 153-157.

The plan is learned with the same driver, so its own lap takes the lip nose
up too. With the rule every hull lands in the plan's stepping: 169.3, 173.4,
173.6 and 172.8 u/s at the lip for hulls 1, 3, 5 and 7.

**Which takeoffs it touches.** `ai_speed_plan_sweep::takeoff_census` lists
every takeoff of every layout, both directions: Pulse 11, Pure 1, HD 8, 2048
28, Omega 28. Two dive, on both 2048 and Omega: `sol`'s lips at 2859 (run-up
slope -0.56) and 3556 (-0.71). The steepest run-up anywhere else is -0.37
(Pulse `09_Track`), then -0.34. So no other layout's line, plan or race moves:
`race_ground_truth`'s twelve circuits print the same lines before and after,
and no determinism reference moved.

#### Before and after

A field of seven, VENOM, slot 0 sitting out, 12,000 ticks, respawns per craft
(slots 1 to 7), and craft with a flying lap (`OAG_SWEEP=1` on
`sol_ground_truth::a_field_of_seven_laps_*`):

| | before | lap | after | lap |
| --- | --- | --- | --- | --- |
| 2048 Novice | 19/35/33/34/33/3/20 | 1 of 7 | 2/1/2/3/0/0/1 | 7 |
| 2048 Skilled | 21/8/33/35/34/20/35 | 1 | 1/2/0/2/3/1/0 | 7 |
| 2048 Elite | 21/17/35/24/3/7/1 | 3 | 0/2/0/0/4/2/2 | 7 |
| 2048 Ace | 21/3/22/22/5/6/1 | 4 | 3/3/0/1/2/0/13 | 7 |
| Omega Novice | 19/9/28/5/32/3/35 | 3 | 2/0/0/5/1/0/1 | 7 |
| Omega Skilled | 20/11/7/3/21/21/26 | 3 | 4/0/0/1/0/0/0 | 7 |
| Omega Elite | 9/9/10/3/8/2/9 | 7 | 2/0/0/1/1/1/1 | 7 |
| Omega Ace | 9/4/8/7/5/0/1 | 7 | 0/0/1/1/1/0/0 | 7 |

Before, every respawn was a `ResetZone` relocation to 3262-3280. The claim
test stops when the last craft has its flying lap: 11,095, 9,917, 8,942 and
11,787 ticks on 2048 (Novice to Ace) and 11,189, 9,794, 8,501 and 8,351 on
Omega. Shield was not measured in this lane, per lap or at the end of the run.

The three parts, added in order (respawns per craft; craft with a flying lap):

| | nose up only | and the line and the full pace share | and no level margin (the rule) |
| --- | --- | --- | --- |
| 2048 Novice | 19/34/13/24/34/2/5; 2 | 4/9/0/8/0/0/1; 7 | 2/1/2/3/0/0/1; 7 |
| 2048 Skilled | 19/11/4/4/1/5/4; 6 | 5/6/0/3/4/0/0; 7 | 1/2/0/2/3/1/0; 7 |
| 2048 Elite | 6/3/1/3/2/3/1; 7 | 9/8/0/5/1/1/2; 7 | 0/2/0/0/4/2/2; 7 |
| 2048 Ace | 1/0/29/1/1/0/4; 6 | 1/1/1/2/2/0/2; 7 | 3/3/0/1/2/0/13; 7 |
| Omega Novice | 13/0/0/0/33/3/2; 5 | 2/0/0/5/1/0/1; 7 | the same |
| Omega Skilled | 3/1/1/2/3/9/1; 7 | 4/0/0/1/0/0/0; 7 | the same |

**2048 and Omega: ported.** One rule, both measured, each pinned by its four
levels (`sol_ground_truth::a_field_of_seven_laps_2048_sol_at_*` and
`..._omega_sol_at_*`).

#### Tried and not kept

- **No character back in traffic on the approach** (a slack of zero whatever
  the rivals do). On the second column's rule the eight runs summed 83
  respawns against 98, with the same craft lapping. Not separated from the
  field's run-to-run scatter, and a field held to one line runs nose to tail
  and sticks (`craft_sticking_ground_truth`, the reason `planned::plan_slack`
  hands character back in traffic at all).

#### Still open on `sol`

- **The gap is still missed 5 to 10 times a run on 2048** (1 to 3 on Omega):
  a craft in traffic more than about 7 units off the line misses the pad.
- ~~**A relocated craft loops at the earlier gap**~~ (2026-12-16): the line ran between two
  speed pads and a put-back craft clipped one ([below](#the-line-between-two-pads-2026-12-16)).
- **A reset-volume respawn at 4100-4199**, 2 to 7 a run at Novice and
  Skilled on both titles. Not looked into.
- The claim's window is thin where a craft loops: 2048 Ace has 213 ticks to
  spare and Novice 905, Omega Novice 811.
- ~~**A finished race's field is all traffic**~~ (2026-12-13): fixed the same day, a finished
  craft keeps its fix ([above](#a-put-back-does-not-replay-a-miss-2026-12-13)).

### The line between two pads (2026-12-16)

**Rule (ours):** on a takeoff run-up, where a speed pad lies on both sides of the line and one of
them is within 2.5 units of it, the line moves to the middle of the road between them, eased over
120 units before, and its corridor narrows to that road
(`oag_raceplay::takeoff_line::between_pads`). It reads the track's pads and nothing else. A pad on
one side only, a line already on a pad and a pair wider than that move nothing. Chosen, not measured.

**Why** (2048 `sol`, Ace, measured in this engine, confidence 90). Before the lip at line sample
1118 two pads lie abreast: one from 17 to 3.25 units left of the authored line, one from 0.5 to 14
units right. The speed plan's lap takes neither. A craft that clips the right one leaves the lip 30
units/s quicker (180 to 194 against 147 to 158 at 1140), overflies, lands 25 to 32 units left of the
line at 1295 to 1313, swings back across it and leaves the road at 1349 to 1355 into a `Reset`
plane. The reset puts it on the crumb at 942, from which it arrives about a unit right of the line,
on the pad again: 15 times in a row in the failing field. Over 98 fields at Ace, passes that hit the
pad were reset 157 times of 314, passes that did not 2 times of 490.

It is our line's fault, not the physics': the original's driver on our physics passes the same gap
about 4 units left of our line and is never reset from that crumb (49 fields).

**How often a field loses a craft.** One race is one side of a coin, so every opponent's start was
moved by 0, 0.05, 0.1 and 0.2 units either way along and across the track (49 fields), under both
blends of the grid walk
([ai-locate.md](../ghidra/functions/vita-2048-eu-v104/ai-locate.md#the-records-weights-are-a-whole-sixth)).
A field loses a craft when one has no flying lap in 12,000 ticks (`grid_shift_losses`):

| `sol`, VENOM | Before, 8190/8192 | Before, 1/6 | After, 8190/8192 | After, 1/6 |
| --- | ---: | ---: | ---: | ---: |
| Ace | 3 of 49 | 3 of 49 | 0 of 49 | 0 of 49 |
| Elite | 0 | 0 | 0 | 0 |
| Skilled | 0 | 0 | 0 | 0 |
| Novice | 0 | 0 | 1 of 49 | 1 of 49 |

Four or more resets in a row from the crumb at 942: 8 before, 0 after. The blend never caused the
loss, it chose which craft drew it. The 2048 circuits `square`, `park` and `altima` (Ace and Novice),
`tower` and `mall` (Ace) lose nobody in 49 fields with 1/6, nor does `bridge` (Ace) in 24,000 ticks,
its two laps being longer than 12,000.

**What it costs.** The plan's reference hull changes, because a more agile hull's plan now verifies
(lap 3,733 ticks against 3,878), so the field is faster elsewhere too. Resets from the crumb at
3,990 rise (8 to 29 a level before, 15 to 81 after, over the 98 fields, none of them four in a
row). The Novice losses, 0 of 98 before and 2 of 98 after, are the older loop at the 3556 gap
([below](#a-put-back-does-not-replay-a-miss-2026-12-13)), which the same hull was already in (51
runs of four or more before, 47 after). Two of 98 against none is too few to say whether the rule
raises it.

**Other titles.** Over every takeoff the discs author (28 on 2048, 28 on Omega, 11 on Pulse, 3 on
Pure, 8 on HD) the rule fires on `sol` alone. **Omega: ported**, its `sol` has the same pads and all
four levels lap. Pulse's Metropia reversed has a single pad 0.25 units from the line before the lip at
2043, which the rule leaves alone. Pulse (PSP and PS2), Pure and HD are bit-identical: the state
hash every 900 ticks over 3,600, on all 100 layouts.

Dropped, `sol_ground_truth::a_field_of_seven_laps_2048_sol_at_ace` loses slot 3 to 15 respawns.

### A put-back does not replay a miss (2026-12-13)

**Rule (ours):** a reset that takes the crumb the last reset took (`Breadcrumbs::repeats`) is
carried a fraction of one tick further along its launch: the `k`-th repeat by
`frac(k * 0.618034)` of a tick (`breadcrumbs::stagger`). The first reset from a crumb is the
original's relocation untouched, and pose, heading and launch speed stay the original's on
every reset; only where within the tick the launch starts moves, by less than one tick of
travel. A stagger whose move would cross a track surface (`Reset` included) is dropped, so it
never carries a craft through what the pre-integration clip holds it against
(`tests::respawn::a_recovery_pose_inside_a_reset_volume_gives_up_instead_of_looping` caught a
craft carried 0.5 units through a `Reset` plane). Chosen, not measured.

**Why** (2048 `sol`, Ace, measured in this engine, confidence 85). With the push delivered
through the lane ring, slot 1 (`feisar2048\3`) of the measured field missed the gap at
3556-3622 once in traffic (12 to 16 units right of the line, off the speed pad) at tick 2023,
and was then put back at line index 3276 33 times in a row, about 311 ticks apart, so it had
no flying lap in the 12,000-tick window
(`sol_ground_truth::a_field_of_seven_laps_2048_sol_at_ace`).

- Every repeat flew the same approach: put back at 3276-3280 at 85-95 u/s, 123 u/s by
  3529, the speed pad, 166 u/s at the lip, 1.5-2.7 units left of the line.
- It met the far deck at index 3617-3619 about 2.5 units under the line. A lone craft of the
  same hull on the same approach (`gap_run_up_trace`, `OAG_SOL_LONE`) reads the same to
  0.1 unit and 0.5 u/s, and lands on one pass and is pinned on another: Ace 2 of 2 landed,
  Skilled 1 of 2.
- On a miss the craft stops dead at (-466.46, 2275.95, -87.6) for 25 ticks while its velocity
  grows from 178 to 183 u/s. The pre-integration clip
  ([`wall/clip.rs`](../../crates/physics/src/wall/clip.rs), the original's pass 1) meets
  the far deck's top (a `Floor` triangle, normal (0.34, 0.82, -0.46)) about 3.1 units down the
  velocity and backs the craft off every tick, without touching the velocity. The craft centre
  is 1.0 unit above the deck's plane (`(position - hit) . normal`, printed), but the front
  hover probe, 1.125 under and 4.5 ahead of it on a hull pitched 6.5 degrees further nose
  down than the deck, starts about 0.6 units below that plane (computed from those numbers,
  not printed), so no probe finds the deck. The craft is never grounded, and slips under
  the edge when its velocity has turned far enough down.
- Landing or being pinned is decided by where in the tick the craft reaches the edge. At this
  project's fixed tick (ADR-0007) a reset from the same crumb at the same latched speed
  replays that to the bit, so one pinned pass is every pass after it. The original's frame
  time varies, so its repeats do not replay.

Nothing the driver carries through a put-back explains it: the push is 0 and the ring idle on
those passes, and a lone craft with no history makes the same two outcomes. The probe and the
clip read as the original's as far as ported (`Ship_CastHoverProbes`, `0x0884a0b4`;
`Body_StepWorld`'s pass 1, `0x0884f70c`), so the pin is left alone. This project's own
catch for a hull through a surface, `oag_physics::hover::sweep`, is in the failure path too and
does not fire: it sweeps the probes' travel, and the clip leaves the craft none.

**Before and after** (`OAG_SWEEP=1`, 12,000 ticks, respawns per craft, slots 1-7, the push
through the lane ring):

| field | without the rule | with it |
| --- | --- | --- |
| 2048 Ace | 33/0/0/0/0/0/0, slot 1 no flying lap | 2/0/0/0/0/1/0, 7 of 7 |
| 2048 Skilled | 0/4/0/2/0/2/0 | 1/4/0/0/0/4/0 |
| 2048 Elite, Novice; Omega Novice, Skilled, Elite | 7 of 7 | 7 of 7 (0-4 each) |

Reverting the rule turns `a_field_of_seven_laps_2048_sol_at_ace` red again. The parked-field
reset rows on `13_Track` (`novice_jump_ground_truth::the_parked_field_is_put_back_where_the_original_puts_it`)
and the regression gate's twelve circuits are unchanged. On the weaponless `recommit_board`
(16 seeds) the rule moves only `05_Track`'s Elite cells, where resets repeat: RAPIER respawns
5.2 to 4.1 per race and walls 46 to 36, PHANTOM respawns 1.4 to 1.6 and walls 64 to 65; every
other cell is bit for bit the same. The RAPIER Elite gain is one race: seed 11 goes from 21
respawns, 121 wall ticks and a 29.6 s mean lap to 10, 21 and 28.84 s, the worst race of the
64 on `05_Track` (main's worst reads 25).

**After the finish the field read everyone as traffic; a finished craft now keeps its fix.**
Over 24,000 ticks the seven `sol` fields reset 25 times before tick 12,000 on 2048 and 6 on
Omega, and 142 and 83 times after. The race is three laps: from about tick 12,000 every craft
has `finish_tick`, and its `Standing` froze at the line, so `RaceSim::field_for` measured every
rival within a unit or two. Every driver then read traffic, took its full character back on the
diving approach, and a craft whose bias is far off the line (2048 Skilled slot 5, -0.72, 7 to 9
units left) missed the speed pad every pass and looped: 35 resets from tick 13,863. The same
gap 0 held a finished craft's Turbo: the gate's craft ahead read gap 0 (2,914 held ticks on the
energy-turbo field, whose AI drew both its energy turbos after the finish).

The rule, ours: a finished craft's `Standing::update` keeps `progress` and `course_index` live
and counts nothing (lap, gate, clock and finish tick stay as the crossing left them), and
`field_for` folds a gap with a finished craft in it to half a lap either way, as the fire law's
gap is folded (`0x0883d3c0`). Over 24,000 ticks the `sol` fields then reset only before the
finish (2048 Ace `[2, 0, 0, 0, 0, 0, 0]`, Skilled `[0, 2, 0, 0, 0, 4, 0]`; slot 5's 35 are
gone), and the regression gate is unchanged. Pinned by
`standing::tests::a_finished_craft_keeps_its_fix_and_counts_nothing`.

**A finished craft fires nothing**, the original's law (`Ship_FireHeldWeapon` refuses unless
the craft's race state is 1, which it leaves at its last crossing:
[weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#a-finished-craft-does-not-fire-read-2026-12-14),
confidence 85). Real gaps alone let finished craft shoot each other: `ai_dekonstruct_black_board`
(seeds 1-8) went from 19 destroyed to 38, all of the rise after the finish (6 before it in
both). With the gate it reads 8 (6 before, 2 after): finished craft had been firing at gap 0
too. Pinned by `ai_dekonstruct_black_ground_truth::venom_seed_3` (4 destroyed without the
gate, bound 1). The energy-turbo field's witness keeps seed 2: the default race deals its
AI energy turbos after the finish, where nothing is fired.

**Re-baselined by the ring and the stagger, each with its measured cause:**
- `ai_dekonstruct_symptoms_ground_truth` field `05_Track` RAPIER dead stops 4 to 5: seed 1's
  draw (1 to 5 with the stagger). Not a cost of the rule. Paired over seeds 1-48, stagger off
  against on: dead stops 161 against 167 (+0.12 a seed, standard error 0.35), respawns 309
  against 314 (+0.10, 0.33); 31 seeds equal, 10 worse, 7 better. Seeds 1-16 alone read 46
  against 58, seed 13 alone 9 against 17. Every stop is at the first jump's lip (samples
  205-208), the short relaunch of "After a reset, the relaunch falls short"; the stagger only
  moves where within a tick a repeat relaunch starts, so it changes which repeat clears the
  lip, not the relaunch speed. With no systematic movement there is no compensating term to
  remove (the mixed-results rule); the lip itself stays open under that section.
- `ai_fork_split_ground_truth::wipeout_2048s_re_commit_runs_every_tick`: 3,000 to 6,000
  ticks. With the ring the cathedral Elite field re-commits twice by 4,000 ticks (both on one
  phase) and the third time by 6,000. The claim, more than one phase, is kept.
- `split_screen_ground_truth::the_stored_name_is_the_tag_over_the_first_seats_craft`: seed 40
  to 46, as its doc asks when steering moves the field (41-45 also miss the framing).
- `energy_turbo_ground_truth`'s field witness: seed 2 pinned. With the ring the default race
  deals its AI energy turbos only after the finish (ticks 8,183 and 10,517), and a finished
  craft fires nothing (above). The mod is not balanced for; the fixture finds a mid-race draw.

**2048 and Omega: ported.** One rule in the reset path every title runs, pinned on both by
the seven `sol` fields.

### Fields that get stuck: the census (2026-12-25)

Every circuit of every title, both directions where shipped, VENOM, FLASH, RAPIER and PHANTOM,
Novice and Elite, seed 1, each once with nobody in slot 0 and eight rivals and once with an autopilot
there and seven: 20,640 rivals under each driver, 2,752 races of 30,000 ticks
(`crates/raceplay/tests/stuck_census.rs`, `OAG_SWEEP=1`; `OAG_CENSUS_TITLES`, `_CIRCUITS`, `_LEVELS`,
`_CLASSES`, `_DRIVERS`, `_FIELDS` and `_SEEDS` narrow it, `OAG_CENSUS_TRACE=slot,from,to,every`
prints one craft). A *loop* is more than two put-backs in a row within 120 units and 1,200 ticks of
the one before. A *stay* is time spent within 15 units of one point while racing.

| 20,640 rivals a driver | original's driver, before | after | ours, before | after |
| --- | --- | --- | --- | --- |
| put-backs | 1,423 | 1,170 | 6,240 | 1,435 |
| craft that never finish | 1 | 0 | 35 | 2 (neither stuck, below) |
| craft in a loop (longest) | 67 (13) | 0 | 98 (170) | 1 (3) |
| craft with a stay of 4 s or more | 71 | 4 | 131 | 99 |
| craft with a stay of 6 s or more (longest, ticks) | 25 (19,378) | 0 (323) | 93 (7,372) | 3 (421) |
| craft destroyed | 689 | 641 | 278 | 260 |

The pinned rule puts a craft back at four seconds, so a stay just past that is the rule at work.

Four causes, each with its own section: the original's field kept steering at a road it had fallen
under ([The re-commit's guards](#the-re-commits-guards-2026-12-11)), a slow-turning hull met a gap too
slowly ([A gap is approached at the plan's pace](#a-gap-is-approached-at-the-plans-pace-2026-12-10)),
a craft was put back before the jump it cannot make for as long as it missed it
([The third fall at one place](#the-third-fall-at-one-place-2026-12-25)), and a craft pushing at a wall
never came to the stop the rescue waits for
([A craft pinned in one place](#a-craft-pinned-in-one-place-2026-12-25)).

**2048 and Omega: ported.** Every title runs the same code and is in the same census.

Lap times and shields, before -> after, for every circuit where a level's lap
moved by half a second or a shield by five. Mean lap of the craft
that finished, then the mean shield **per lap** (at each lap's end) and at the **end of the run**.
Novice laps slower than Elite on every circuit under our driver, before and after. The original's
driver laps both levels within half a second of each other on most circuits when nobody is ahead of
it, before and after: its level acts through the gap to the player.

| Driver | Title | Circuit | Novice: lap, per-lap / end shield | Elite |
| --- | --- | --- | --- | --- |
| original | 2048 | Anulpha_Pass | 40.0 s, 171 / 167 -> 40.5 s, 170 / 161 | 39.9 s, 131 / 123 -> 40.3 s, 131 / 119 |
| original | 2048 | arena | 61.4 s, 153 / 137 -> 61.2 s, 151 / 127 | 61.2 s, 115 / 94 -> 60.8 s, 113 / 91 |
| original | 2048 | mall | 64.9 s, 159 / 141 -> 65.1 s, 160 / 146 | 64.6 s, 117 / 103 -> 64.5 s, 117 / 104 |
| original | 2048 | sol | 67.7 s, 172 / 167 -> 66.4 s, 166 / 161 | 67.8 s, 129 / 120 -> 66.2 s, 125 / 114 |
| original | 2048 | square | 61.2 s, 162 / 149 -> 61.0 s, 158 / 144 | 60.6 s, 118 / 105 -> 60.6 s, 119 / 109 |
| original | 2048 | tower | 88.2 s, 152 / 136 -> 88.3 s, 150 / 136 | 87.3 s, 116 / 100 -> 87.3 s, 117 / 105 |
| original | omega | altima | 91.5 s, 113 / 89 -> 91.0 s, 116 / 99 | 91.4 s, 84 / 70 -> 90.6 s, 85 / 71 |
| original | omega | arena | 73.8 s, 112 / 85 -> 74.4 s, 108 / 83 | 73.0 s, 83 / 63 -> 73.9 s, 81 / 62 |
| original | omega | mall | 77.2 s, 113 / 91 -> 77.7 s, 117 / 104 | 77.2 s, 85 / 67 -> 76.9 s, 84 / 67 |
| original | omega | sol | 78.2 s, 122 / 106 -> 78.9 s, 122 / 109 | 77.0 s, 90 / 83 -> 77.4 s, 90 / 80 |
| original | omega | square | 73.0 s, 118 / 98 -> 73.5 s, 117 / 102 | 73.2 s, 86 / 73 -> 72.5 s, 86 / 69 |
| original | omega | tower | 105.3 s, 112 / 85 -> 105.5 s, 113 / 89 | 104.6 s, 86 / 68 -> 105.4 s, 87 / 69 |
| original | pulse | 23_Track | 52.3 s, 106 / 78 -> 50.4 s, 113 / 95 | 46.0 s, 70 / 50 -> 45.1 s, 75 / 59 |
| original | pulse-ps2 | 23_Track | 51.7 s, 106 / 77 -> 50.4 s, 107 / 94 | 47.0 s, 71 / 48 -> 44.7 s, 72 / 57 |
| ours | 2048 | altima | 99.7 s, 176 / 176 -> 100.0 s, 176 / 175 | 84.8 s, 126 / 122 -> 84.1 s, 126 / 125 |
| ours | 2048 | cathedral | 93.5 s, 176 / 172 -> 94.0 s, 175 / 175 | 77.1 s, 117 / 119 -> 77.1 s, 117 / 119 |
| ours | 2048 | mall | 72.0 s, 175 / 165 -> 72.5 s, 176 / 178 | 64.8 s, 104 / 90 -> 64.9 s, 107 / 97 |
| ours | 2048 | sol | 76.2 s, 169 / 167 -> 79.1 s, 172 / 172 | 68.6 s, 113 / 119 -> 66.6 s, 114 / 117 |
| ours | 2048 | square | 75.7 s, 173 / 180 -> 75.8 s, 173 / 179 | 66.0 s, 112 / 106 -> 66.0 s, 114 / 111 |
| ours | omega | arena | 94.5 s, 124 / 126 -> 93.7 s, 127 / 131 | 80.6 s, 75 / 77 -> 80.4 s, 76 / 76 |
| ours | omega | mall | 87.4 s, 137 / 131 -> 86.7 s, 137 / 134 | 77.6 s, 72 / 59 -> 77.7 s, 70 / 58 |
| ours | pulse | 07_Track | 79.2 s, 128 / 129 -> 78.1 s, 125 / 131 | 59.2 s, 88 / 88 -> 59.2 s, 88 / 88 |
| ours | pulse | 23_Track | 74.3 s, 131 / 131 -> 73.5 s, 133 / 135 | 57.6 s, 81 / 82 -> 57.6 s, 81 / 81 |
| ours | pulse-ps2 | 07_Track | 79.1 s, 125 / 126 -> 78.5 s, 127 / 129 | 59.2 s, 68 / 65 -> 59.2 s, 68 / 65 |
| ours | pulse-ps2 | 23_Track | 75.1 s, 121 / 126 -> 74.4 s, 121 / 126 | 58.1 s, 64 / 58 -> 58.1 s, 64 / 58 |
| ours | pure | Manor Top | 92.3 s, 98 / 94 -> 93.4 s, 97 / 98 | 78.4 s, 83 / 69 -> 77.0 s, 76 / 71 |

**What is left.**

- `bridge` (2048), VENOM Novice: slot 5 drives cleanly, never put back, at about 173 s a lap, so its
  third lap ends some 2,000 ticks past the census.
- The places where our driver runs into the scenery are the same as before; it now loses four
  seconds there and not a minute. By how many craft stay 240 ticks or more: Pulse `23_Track` at line
  samples 1850 and 2050 and `07_Track` at 2140 and 2370 (Novice, the turn after the climb), 2048 and
  Omega `arena` at 2740, `mall` at 4115, `tower` at 7000, `cathedral` at 4620, `bridge` at 7780.
  The steering that puts a craft there is not read.
- Pure's Chenghou Project, VENOM, the original's driver: slot 6 stays 323 ticks at sample 2653 in
  one race at each level. Not traced.
- Our driver, one craft: Pure Sol 2, FLASH Elite, is put back three times in a row at sample 2550, the
  third time past the place.

### The third fall at one place (2026-12-25)

**Ours, a rule against a loop; the count of two is chosen, not measured.** A reset puts a craft back
on its oldest crumb ([reset-relocation.md](../ghidra/functions/psp-pulse-usa/reset-relocation.md)). An
AI craft that has been put back twice from one place on one lap, and falls there again, is put down
past it (`crates/raceplay/src/repeat_falls.rs`): on the first sample of its own line that has road under
it, lies past any gap within 160 units ahead (what a full ring of crumbs spans), and does not carry
the track's own no-crumb flag. It goes down at the reset's own height and speed. Its crumbs start again
there, so its next fall does not take it back over the first.

It does not decide *whether* a craft is reset, only where a third reset puts it, so a craft that is
racing, stunned, held, in a pile-up or on the grid never meets it. A craft that a person flies always
gets the original's reset. The craft loses the time of three falls and gains the length of the gap.

**What it is for.** 2048's `sol` has a gap at line samples 3556-3622, and its track data puts a craft
back at about 3274. A craft that arrives a unit or two short there misses the same jump again. On the
title's own event ("2050 - Event 6-1", the original's driver) seven craft were put back 6 to 63
times each, and one never finished its first lap; with the rule all seven finish and the most any is
put back is four (`vita_2048_original_ai_ground_truth::the_field_finishes_sol`). Omega ships the same
circuit and loops the same way.

Neither 2048's reset nor Omega's has been read: this rule stands on Pulse's. HD's resetting state is
`Ship_UpdateResetting` (`0x000e2f48`); the first addresses to try are HD's dispatcher table
`0x000eb2e4` and 2048's `Ship_SetState` (`0x811c711e`).

### A craft pinned in one place (2026-12-25)

**Ours; the radius and the time are chosen from the census, not measured on an original.** The stall
rescue takes a craft under one unit per second for two seconds. A craft pushing at a rail shuffles
along it at one to three units per second, one that a neighbour nudges twitches, and one standing on
its tail bounces at up to twelve. Each twitch started the two seconds again. Traced: 2048 `mall`,
RAPIER Novice, 7,372 ticks at sample 4115, until the wall had taken its shield; Pulse `07_Track`,
PHANTOM Novice, 525 ticks at sample 2140 at about 1.5 units per second with its nose in the wall;
`05_Track` on the PS2 disc, RAPIER Novice, 591 ticks nose up at 0 to 12 units per second.

An AI craft that keeps its throttle open for 240 ticks without getting 15 units from where the
scenery first held it is now put back (`crates/raceplay/src/pinned.rs`, through the stall rescue's own
cooldown and give-up). Of the stays in the Novice fields, those of 1.5 to 4 seconds thin out from 193
to 6 per half second, craft that free themselves; from four seconds on the count stays level, craft
that do not.

**What it does not fire on.** It counts only on ticks around a touch of the track's walls or floor by
the hull, or with nothing under the hover probes. So a craft that other craft hold up on the open
road is not counted. A stun or a slow-down starts it again, and so does finishing; a craft on the grid
has its throttle shut. A craft that has turned round moves, and leaves the 15 units.
Pinned by `a_craft_bouncing_on_its_tail_is_flagged_and_one_held_up_on_the_road_is_not` and
`stuck_census::a_craft_pinned_to_the_scenery_is_put_back`.

### A gap is approached at the plan's pace (2026-12-10)

**Law (ours):** over the `TAKEOFF_RUNUP` (75 units) of road before any run of
unsupported line samples, whatever the run's length, a planned driver takes
the plan's target whole (`Line::is_gap_approach`, `planned::Approach::Gap`),
as it does on a diving takeoff. A takeoff needs `TAKEOFF_MIN_RUN` (40)
unsupported samples; a gap shorter than that was approached at the corner
margin (`plan_margin`: 0.55 Novice to 1.00 Ace), and a margin is speed the
craft then lacks over the gap.

**Evidence (Wipeout Pure, Manor Top, line samples 376-397, a 22-sample,
about 35-unit gap; measured in this engine, confidence 85).** An Elite VENOM
under Pure's handling met the lip at about 69 u/s against a plan target of
about 87 (pace 85), left the ground at 373, struck the far face at about 392
(72 to 41 u/s), fell into the reset surface and was put back 150 to 270
samples earlier, to fall again: 49 to 81 respawns in a lone 30,000-tick run,
905 to 1,259 in a field. The two takeoffs the census finds on Pure (Chenghou
lip 3, Manor Top lip 2232) were never the problem. Shortening
`TAKEOFF_MIN_RUN` to 20 alone changed nothing (352 and 287 respawns): the
cause is the margin on the approach, not the takeoff shape.

Holding the plan over the unsupported samples themselves too was tried and
dropped: Manor Top clears either way, and Blue Ridge's field contact rose four
to six times with it.

**Before and after** (Pure, `crates/game/tests/ai_speed_plan_sweep.rs` with
`OAG_SWEEP_TITLE=pure OAG_SWEEP_EVERY=1`, seeds 0-3, 30,000 ticks; ratio is
the mean lap over the best clean lap any run of the "before" set made with that
handling set and class):

| Manor Top, Pure handling, Elite | before | after |
| --- | --- | --- |
| field FLASH: ratio, respawns | 1.518, 905 | 1.110, 3 |
| field VENOM | 1.538, 1,259 | 1.129, 1 |
| field around a player VENOM | 1.634, 1,213 | 1.133, 5 |
| lone FLASH | 1.211, 81 | 1.112, 0 |
| lone VENOM | 1.213, 49 | 1.109, 0 |

Every Pure circuit, every class, both handling sets: the class medians move by
at most 0.006, Manor Top drops into the band (within 1.08 of the class median)
in every Pure-handling cell and in Pulse-handling lone VENOM (1.144 to 1.139).
Respawns at Novice and Skilled fall too (Pure handling, field: 1,452 to 0 and
688 to 12; Pulse handling 720 to 0 and 46 to 18). On Pulse (every circuit,
both directions, Novice and Elite, seeds 0-1) Elite is unchanged in respawns,
06_Track and 07_Track lap 0.3 to 0.7 s faster; Novice field respawns fall 32
to 2 (FLASH) and 30 to 4 (VENOM), 06_Track 3 s a lap faster. The lone Pulse
board (`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`)
stays all twelve clean, 06_Track 35.0 to 34.9 s, 07_Track 49.0 to 49.1 s.

Title-agnostic: the mask is built from the line's own unsupported samples on
every title. **2048 and Omega: checked, applies** (same sweep, every circuit,
VENOM lone and field, Novice and Elite, seed 0). Elite respawns are unchanged
on both (2048 337 to 336 field, 82 to 82 lone; Omega 6 to 6, 2 to 2). At
Novice, 2048's arena loses its 14 field respawns (lap 80.1 to 68.9 s) and
Omega's park falls from 613 to 88 contact ticks; 2048 Novice lone gains 9
respawns (57 to 66), all on sol, where that craft finished neither before nor
after: the known loop ("Still open on `sol`" above). HD: Elite unchanged
(2 and 1 respawns), Novice 04_Track one more respawn in a single seed.

**The hull's share is a margin too (2026-12-25).** A hull that turns slower than the one the plan was
learned on follows it at a share of its speed in corners (`share_for`). Takeoffs were exempt, short
gaps were not: at Manor Top a slow RAPIER met the lip at 57 u/s for the plan's 90 and never got
over (slot 3 of an Elite field, 15 put-backs in one race). A gap approach is exempt now, in the driver
(`oag_ai::driver`) and in the check that a hull can fly the plan (`plan::adapt::verify_at`); at most
3 put-backs a craft (`stuck_census::a_slow_turning_hull_clears_manor_tops_short_gap`).

Left at Manor Top: the PHANTOM plan itself holds 77 to 78 u/s at that lip, which only just clears (236
crossings fell and 24 cleared at that speed; at 80 and more all clear; the original's field crosses
at 97 to 178). The plan search lowers the lip for a wall it meets at about sample 444 and settles on
the least speed that clears. The third-fall rule bounds it.

Pinned by `oag-ai`'s `an_elite_takes_the_plan_whole_into_a_gap_too_short_to_be_a_takeoff`
and, on the disc, `pure_race_ground_truth::an_elite_opponent_clears_manor_tops_short_gap`
(4 respawns on the first laps without the rule, 0 with).

### Blue Ridge's line sits above its road (2026-12-12)

**Law (ours):** the cast that marks a line sample unsupported (`spline::racing_line`)
reaches the craft's probe reach above and below the lifted line point, plus the
line's **seat**: the median, over the line's samples, of the first road within
`BENEATH_LINE` (15 units) under the point, less `HOVER_LIFT`, never below zero
(`spline::line_seat`). Nothing is fitted: the window is the distance the rescue
law already treats as "not this line's road", and the median is the circuit's
own data.

**Evidence (Wipeout Pure, Blue Ridge; measured in this engine, confidence 90).**
The disc's control points sit on the road on every layout of the five titles
(`docs/formats/track.md`): the lifted line's median first road is 3.00 to 3.05
units under it, Modesto Heights 2.73. Blue Ridge's sits 7.53 under it (p05 7.34,
p95 7.88): its control points are authored 4.5 units above its road (raw point
to road, median 4.51; every other Pure circuit -0.33 to 0.00; `|down|` is 1.000
on all). The support cast reached one probe reach (the hull's `ride_height`,
5.5) under the lifted point, so it found no road under any of Blue Ridge's 3,220
samples, under Pulse's handling and Pure's alike. A driver drives an
unsupported sample as a gap: no feed-forward into a turn past it, the plan's
target taken whole on the approach, no rescue beneath it. On Blue Ridge that
held every class to the same lap: lone Elite, weaponless, 46.8 (VENOM), 45.9
(FLASH), 46.9 (RAPIER) and 46.8 s (PHANTOM). A PHANTOM traced at the line's
start braked with both airbrakes full at 128 u/s against a target of 153.

**Seat census** (every layout of Pulse, Pure, HD, 2048 and Omega, every main
and route line built): Blue Ridge 4.46; every other line 0.00 to 0.05. The
unsupported masks of the main lines are unchanged on every layout but Blue
Ridge (3,220 to 47 samples) and four whose seat is 0.02: 2048 and Omega bridge
232 to 230, altima 150 to 147.

**Before and after** (Pure under Pulse's craft and handling, as the Pure
campaign in Pulse races it; `recommit_board` with `OAG_WEAPONS`, seeds 1-4, the
player parked; `ai_speed_plan_sweep` with `OAG_SWEEP_TITLE=pure
OAG_SWEEP_CRAFT=pulse`, seeds 1-2, flying laps):

| Blue Ridge, Pulse handling | before | after |
| --- | --- | --- |
| lone Elite lap, VENOM / FLASH / RAPIER / PHANTOM (s) | 46.8 / 45.9 / 46.9 / 46.8 | 43.4 / 39.3 / 39.2 / 38.1 |
| lone Novice lap (s) | 58.8 / 63.0 / 64.4 / 66.1 | 51.5 / 49.2 / 51.7 / 52.1 |
| field Elite, weaponless: contact loss per craft, FLASH / RAPIER / PHANTOM | 30.6 / 34.8 / 36.6 | 15.3 / 24.3 / 22.0 |
| weaponless field eliminations, 32 races | 7 | 2 |
| cells outside the class band (lap over gold, 1.08 of the class median), of 16 | 16 | 1 |

The band is each class's median over the Pure circuits of mean flying lap over
the campaign's time-trial gold per lap; Blue Ridge has no VENOM gold, so twelve
of its cells are judged. The cell left outside is Novice PHANTOM in a field,
1.625 against a median of 1.487. Under Pure's own handling Blue Ridge's lone
Elite RAPIER went 56.7 to 44.0 s and PHANTOM 48.5 to 42.3 s.

**Sinucit is a different story.** Its line was never unsupported (34 of 4,056
samples under Pulse handling), so the fix leaves it bit for bit. Weaponless it
loses no craft in 32 field races; with weapons on, every craft it loses is
weapon fire (55 to 107 shield of weapon damage at elimination), and its weapon
loss per craft (32 to 46, Elite field) sits inside the other Pure circuits'
range (10 to 52). Its laps are inside the band in every cell.

**Still open.** Blue Ridge's craft contact stays two to four times most Pure
circuits' and is spread over the whole lap, not one section; with Sebenco
Climb's (36 per craft, FLASH Elite) it is what eliminates a weaponless craft.
Lowering the line itself onto its road instead moved it both ways (FLASH 15 to
10, PHANTOM 22 to 39 per craft): inconclusive at four seeds.
**Settled 2026-12-12:** those races flew this project's driver by a load fallback, and the
original driver that flies them now loses no weaponless craft on Blue Ridge or Sebenco Climb
([below](#pulses-craft-on-pures-circuits-fly-pulses-driver-2026-12-12)).

Pinned on the disc by `pure_race_ground_truth::every_pure_circuit_decodes_geometry_collision_and_a_spline`,
which asserts every Pure circuit's line reads road under nine tenths of it
(Blue Ridge 3,220 of 3,220 over a gap without the seat, 47 with).

**The matrix** (`recommit_board`, VENOM, weapons on, Elite and Novice, field
and lone, before and after on the same seeds): 2048 cathedral (8 seeds), Omega
park and subway, Pulse `05_Track` and `01_Track` (4 seeds) print the same rows
bit for bit, as does every Sinucit row; the lone Pulse board
(`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`)
prints the same twelve lines. 2048 bridge, whose mask moved by two samples,
re-rolls both ways: Elite field wall ticks 164, 314, 342, 177 to 54, 137, 286,
53; Novice field 104, 28, 75, 11 to 136, 161, 980 (one respawn), 1; laps
within 2 per cent. Omega altima and bridge were not run.

**2048 and Omega: checked, applies.** The rule is title-agnostic and reads
only the line and the collision; their lines' seats are 0.00 to 0.05, so only
the bridge and altima masks above move.

### Pulse's craft on Pure's circuits fly Pulse's driver (2026-12-12)

**Law (ours, from the load's own structure):** a two-title race reads the original opponent's
tables and laws as the **craft's** title's, off the craft's disc
(`load::sim`, `original_tables::read` and `original_laws::resolve` take `craft_title`). The
driver is the craft's engine's, like the handling, the physics and the finished-thrust table
the same load already read off the craft's disc. Nothing is fitted.

**What it fixed.** The load read the tables in the **circuit's** title's shape off the
**craft's** disc: Pulse's craft on a Pure circuit looked for Pure's one legacy block
(`Data\XML\AIRaceStats.xml`) on Pulse's disc, which ships per-class files instead, never found
it, and `RaceSim::use_original_ai` fell back to this project's driver ("AI: this project's
driver flies (no original tables for this title and class...)" in the race-start log, on every
race of a mod campaign booted on Pulse that races Pure's circuits). Every weaponless contact
elimination reported on those races was that fallback.

**Mechanism of the fallback's losses (this project's driver, measured in this engine,
confidence 85).** `recommit_board` with `OAG_CONTACTS` splits each run's craft contact into
episodes (a pair touching with gaps under 30 ticks). On Sebenco Climb, Chenghou and Blue
Ridge, 85 to 90 % of the contact loss is in episodes of 60 ticks or more, and 83 to 89 % in
episodes that begin nose to tail: the follower 6 to 7 line samples (9 to 10 units, against a
hull 13 long) behind the leader, laterally within 2 units, at the leader's speed. Traced (Sebenco,
PHANTOM, seed 1, slots 1 and 4, ticks 2200 to 2500): the leader brakes at 100 for its speed
target while the follower holds full thrust and no brake, pushing it for 627 contact ticks.
`field_for` files a rival within 16 units along and 12 across as `alongside`, exclusively, so
the follower's `caution` (which reads only `ahead`) never lifts, and `social`'s contact floor
returns zero for a rival dead astern on a straight. Pulse's own circuits show the same shape at
a lower rate (49 to 71 % of their loss). This driver's handling of a craft dead ahead is
fixed since ([below](#this-projects-driver-does-not-push-a-craft-nose-to-tail-2026-12-12)); it no longer flies these races.

**Before and after** (`recommit_board`, `OAG_WEAPONS=off OAG_CONTACTS=1`, PHANTOM and RAPIER,
Elite and Novice, seeds 1-16, field only, the player parked: 64 field races per circuit; before
is what flew, this project's driver; after is the original at the level the game flies each
difficulty at). Contact loss and eliminations are per craft per race; shield is the mean pool
of the Elite rows, at lap 4's end (per lap) and when the run stops (end of run):

| circuit | contact loss per craft | contact eliminations | wall ticks per race | mean lap (s) | shield, lap 4 | shield, end of run |
| --- | --- | --- | --- | --- | --- | --- |
| Pure Sebenco Climb | 32.1 to 7.7 | 21 to 0 | 165 to 61 | 48.7 to 35.7 | 71.1 to 90.9 | 62.7 to 90.5 |
| Pure Chenghou Project | 24.3 to 5.8 | 7 to 0 | 631 to 17 | 44.4 to 39.5 | 68.2 to 94.7 | 62.1 to 94.5 |
| Pure Blue Ridge | 27.8 to 5.4 | 5 to 0 | 286 to 51 | 45.7 to 35.6 | 71.2 to 95.5 | 68.3 to 95.4 |
| Pure Modesto Heights | 15.0 to 5.6 | 0 to 0 | 84 to 16 | 34.4 to 33.7 | 77.7 to 95.5 | 75.3 to 95.3 |
| Pure Vineta K | 7.3 to 4.5 | 0 to 0 | 118 to 7 | 27.2 to 31.7 | 93.1 to 97.7 | 92.3 to 97.0 |
| Pulse `01_Track` (reference) | 11.5 to 4.8 | 0 to 0 | 319 to 25 | 28.0 to 36.0 | 87.1 to 93.8 | 86.1 to 93.4 |
| Pulse `05_Track` (reference) | 6.2 to 4.2 | 1 to 0 | 94 to 90 | 28.4 to 37.3 | 89.2 to 94.4 | 86.8 to 93.9 |

The Pulse rows are the two drivers side by side, not a change: a Pulse race already flies the
original, and its rows are bit for bit the same before and after the fix. Per cell, the
original's contact loss on Pure's circuits is 3.5 to 8.6 per craft against 3.6 to 6.1 on the
two Pulse circuits; Sebenco Climb is the top of it (8.6 PHANTOM Elite, 7.4 RAPIER Elite)
over laps 1.2 times `01_Track`'s. Pure's own craft and driver on Sebenco Climb (same board, `OAG_CRAFT` the
Pure disc, Elite, 16 seeds) lose 6.1 (PHANTOM) and 3.6 (RAPIER). Compared against each
driver's own band on Pure's circuits, the excess is the circuit, not Pulse's driver there: see
[Sebenco Climb's craft contact is the circuit's](#sebenco-climbs-craft-contact-is-the-circuits-2026-12-12). The mean laps rise on Vineta K and the Pulse rows because
the original flies a Novice field slower than this project's driver does on a Pulse circuit
(skill -4.5 against Elite's 2.4 on `01_Track`).

**A Novice field flies at skill 2.0 on Pure's circuits.** The original's ambient skill scale is
read off the circuit's `stats.xml` skill curve (`track_stats::ambient_skill_scale`); Pure's
`stats.xml` has none, so every difficulty takes the absent-table value 2.0, and a Novice
field laps Sebenco Climb in 33.6 s against Elite's 33.8 (this project's driver: 56 and 42).
**Open**: which skill a Pulse field should fly a Pure circuit at is not recovered.

**Other two-title pairs** (`recommit_board` with `OAG_CRAFT`, VENOM, weapons on, seeds 1-4,
Elite and Novice, field and lone): Pure's circuits with HD's craft fly the original now (was
this project's driver): Sebenco Climb field wall ticks 243 and 134 to 64 and 15, no
eliminations either side. 2048 `cathedral` with HD's or Pulse's craft and Pulse's
`05_Track` with HD's craft already flew the original; they now fly the craft's title's laws
rather than the circuit's. Wall ticks fell on all but `05_Track` Elite field (110 to 340, the
same five respawns), laps within 2 %; weapon eliminations moved within seed spread
(cathedral HD Elite 7 to 5, Novice 0 to 2; Pulse craft Elite 10 to 8, Novice 0 to 1; the
three new Novice eliminations each lost 90 to 110 shield to weapons and under 8 to contact).
The `05_Track` rise is one 280-tick wall episode of one craft (seed 4, slot 4, line index
2143). Pure's
craft on a Pulse circuit still fall back: Pure's legacy block reads its tweak from the
circuit's `stats.xml`, which a Pulse circuit does not author.

**Pinned** by `two_title_field_ground_truth::pulse_craft_on_a_pure_circuit_fly_pulses_original_driver`
(Sebenco Climb, Chenghou and Blue Ridge load with no "did not read" line and
`use_original_ai` true) and `drive_ground_truth::cross_disc_campaign::a_mod_campaign_races_another_discs_classic_circuit`
(the game's race-start line says the original flies). Reverting the load turns both red.
Same-title races are bit for bit unchanged: Pulse `05_Track` and `01_Track`, 2048
`cathedral` (8 seeds) and Omega `park`, both drivers, and the lone Pulse board.

**2048 and Omega: checked, applies.** The rule reads only which title the craft are from; a
2048 or Omega race with its own craft is unchanged (above), and 2048 with HD's or Pulse's
craft now flies the craft's laws.

### Sebenco Climb's craft contact is the circuit's (2026-12-12)

**Finding (measured in this engine, confidence 80): Pulse's original driver does nothing on
Sebenco Climb that it does not do on Pure's other circuits.** Its higher craft-contact loss
there (9.3 per craft per race, PHANTOM Elite, weaponless) is two factors that multiply, and
neither is specific to Pulse's driver on Sebenco:

- **The circuit.** Sebenco Climb costs about 1.5 times the craft contact of Modesto Heights,
  Chenghou Project and Blue Ridge for **both** drivers: Pulse's 1.47 times, Pure's own 1.51
  times.
- **The driver and craft.** Pulse's driver with Pulse craft loses about 1.5 to 1.6 times what
  Pure's driver with Pure craft loses on **every** Pure circuit: 1.50 on Sebenco, 1.58 on
  Modesto and Chenghou, 1.61 on Blue Ridge. This is confounded with pace: Pure's craft lap
  these circuits 7 to 12 % slower under Pure's handling.

The earlier reading ("Pure's own craft lose 6.1 on Sebenco, inside the Pulse band, so the
excess is Pulse's driver") set one driver's Sebenco against the other driver's band. Each
against its own band, the two drivers rise on Sebenco by the same factor.

`recommit_board`, `OAG_AI=original OAG_WEAPONS=off OAG_NO_LONE=1 OAG_DIFFICULTY=elite
OAG_CONTACTS=1 OAG_CONTACT_LINES=1 OAG_CLASS=PHANTOM OAG_SEEDS=64`, the parked player's
episodes left out. Pure's driver is the same board with `OAG_CRAFT` set to the Pure disc. Each
number is a mean per craft per race over 64 seeds, with its standard error. Contact is the
`ROW` line's `pair` column. Shield is the mean pool at each lap's end (per lap) and when the
run stops (end of run):

| circuit | driver | lap (s) | wall loss | contact loss | shield per lap (laps 1-5) | shield, end of run |
| --- | --- | --- | --- | --- | --- | --- |
| Sebenco Climb | Pulse | 33.1 | 3.8 | 9.3 ± 0.4 | 95.5, 93.2, 90.3, 87.8, 86.4 | 86.3 |
| Modesto Heights | Pulse | 31.4 | 1.1 | 6.4 ± 0.3 | 98.7, 97.6, 96.0, 94.5, 94.2 | 94.2 |
| Chenghou Project | Pulse | 36.3 | 1.4 | 6.3 ± 0.3 | 98.7, 97.0, 95.0, 93.8, 93.2 | 93.2 |
| Blue Ridge | Pulse | 33.0 | 1.5 | 6.3 ± 0.3 | 99.6, 98.2, 96.1, 94.5, 94.3 | 94.3 |
| Sebenco Climb | Pure | 37.2 | 12.1 | 6.1 ± 0.3 | 90.0, 83.5, 77.1, 70.8, 64.7 | 60.8 |
| Modesto Heights | Pure | 33.6 | 1.5 | 3.9 ± 0.2 | 92.9, 90.0, 87.6, 85.5, 83.9 | 83.5 |
| Chenghou Project | Pure | 38.4 | 3.0 | 4.2 ± 0.2 | 84.3, 74.1, 63.6, 53.7, 44.8 | 42.2 |
| Blue Ridge | Pure | 36.8 | 2.4 | 3.9 ± 0.2 | 93.4, 90.1, 87.7, 85.0, 82.6 | 82.3 |

At 16 seeds, RAPIER Elite gives the same shape. Pulse's driver loses 7.0 on Sebenco against
4.9 to 5.6 on the other three. Pure's loses 3.6 against 1.6 to 2.7.

**Where.** Both drivers' worst stretch of 300 line samples is the same one, about 100 to 400
past the line. There the authored AI corridor pinches below one hull's width on a wide road:

- The disc's own `ai_bound_left` and `ai_bound_right` close from 19 units apart at sample 100
  to 0.1 to 3 at samples 200 to 260.
- At 240 both bounds lie right of the racing line (0.26 and 0.91; Pure authors
  `racing_line` 0 throughout).
- The road between the walls is 41 to 71 units wide there (a lateral cast from the line). The
  line runs 8 to 9 units off the left wall.

The stretch costs Pulse's driver 2.48 per craft and Pure's 2.22, where the worst stretch of
the other three circuits costs 1.4 to 2.0 and 0.9 to 1.3. Over half of it falls on laps 2 to
5, so it is not a start pile-up. Traced (PHANTOM, seed 4, slots 3 and 4, lap 1): two craft
enter side by side, 16.7 units apart across the line. By sample 151 they are 4.6 apart, less
than the 5.5-unit hull, and they rub for 80 ticks at full thrust. The rest of Sebenco's
excess is spread round the lap: outside that stretch Pulse's driver loses 6.3 against 3.8 to
4.8 elsewhere.

**Not the cause:**

- **The corridor.** The scratch counterfactuals widened the original driver's corridor (the
  bounds fed to `TrackPoint`) to at least 6 units either side of the line, on the pinch alone
  and on the whole lap, and to 15 units on the open right side of the pinch. Sebenco's contact
  read 10.2, 8.5 and 9.4 (16 seeds, ± about 0.7), against 9.0 unwidened, and its walls rose.
  The pinch marks where the field funnels; opening it does not lower contact, and it would
  override authored data in any case.
- **A pile-up at one spot.** The worst stretch is about a third of the excess, spread over
  every lap.
- **The pair push.** Contacts that begin from behind (closing above 5 units a second) carry
  41 to 47 % of the loss on Sebenco, as on the other circuits.
- **Craft size against lane width.** Pulse's hull is wider than Pure's on every circuit, so it
  cannot make Sebenco stand out.
- **Per section, Pulse against Pure.** No section of Sebenco is Pulse's driver's alone. The
  ratio per 200-sample bin runs from 0.9 to 2.9 about the total's 1.50, the largest gaps at
  0 to 200 (+0.68 per craft, lap 1 off the grid) and 800 to 1000 (+0.55). The total is the
  lowest of the four circuits.

What remains, and is not located: why Sebenco Climb as a whole costs both drivers 1.5 times.
More episodes per race (45 against about 35) at about the same cost each (1.3 shield).

### Citta Nuova V: Pulse's craft fly its climbing slalom too fast (2026-12-12)

**Finding (measured in this engine, confidence 70).** On Citta Nuova V, Pulse's original driver
with Pulse craft loses 13.0 shield per craft per race to craft contact and 16.2 to walls
(PHANTOM Elite, weaponless). That is the worst of Pure's circuits. Most of it is not the two
factors that explain Sebenco Climb
([above](#sebenco-climbs-craft-contact-is-the-circuits-2026-12-12)). It comes from one stretch:
the climbing slalom at line samples 500 to 1500. Pulse's craft arrive there faster than Pure's,
and the stretch's crests throw them off the road.

**Located.** The same board as above, 64 seeds, with a scratch per-sample split of each craft's
wall and contact loss (the board's `PAIRBIN` bins, plus the same for `wall_shield_charged_of`).
Values are per craft per race, ± their standard error:

| driver | wall, samples 500-1500 | wall, rest of lap | contact, 500-1500 | contact, rest of lap |
| --- | --- | --- | --- | --- |
| Pulse (Pulse craft) | 13.0 ± 0.2 | 3.2 ± 0.2 | 5.2 ± 0.3 | 7.8 ± 0.3 |
| Pure (Pure craft) | 8.0 ± 0.1 | 3.1 ± 0.1 | 2.3 ± 0.1 | 4.7 ± 0.2 |

- **Outside the slalom** the walls cost the two drivers the same, and the contact ratio is
  1.66. That is the driver and craft factor every Pure circuit shows (1.50 to 1.61).
- **Inside the slalom** Pulse's walls cost 5.0 more, and its contact ratio is 2.2. The
  slalom costs Pure's own driver walls too (8.0 of its 11.1), so the stretch is hard for
  both drivers. Pulse's craft make it worse.
- **Shield, Pulse craft:** per lap (laps 1-5) 94.3, 88.0, 81.8, 75.6, 70.8; end of run
  70.8.
- **Shield, Pure craft:** per lap (laps 1-5) 93.7, 89.0, 84.8, 80.8, 76.9; end of run 76.8.
  Pure's mean lap is 41.1 s against Pulse's 37.7 s.

**The stretch.** Line samples 540 to 1250 are a chicane that climbs from about y -22 to +39
over its first part. The racing line swings across a road about 40 units wide. At each
apex (about samples 600, 900 and 1180) it runs 7 to 8 units off a wall, and the authored AI
corridor closes to about 0.1 units there.

**Mechanism.** Pulse's driver sets thrust by schedule: `AIThrust` at the player's place, plus
the formation and the rubber band. Neither title's driver has a thrust term that eases off for a
bend or a crest (only the airbrake on steer saturation acts there). Its only
per-point speed term, the `+0x66` speed floor, raises thrust and never lowers it, and it does
not fire in the slalom. Pulse's driver holds thrust 62 to 74 there. With the player parked,
Pure's sits at its legacy floor of 35, so the gap is the board's setup as much as Pure's
authored pace.

- **Take-off speed.** The slalom has three crests, at about samples 650, 950 and 1250. Traced
  (4 seeds, all seven opponents, whole race), Pulse's craft leave the ground there at 118,
  135 and 130 u/s. Pure's leave at 98, 102 and 109.
- **Long flights.** Pulse's craft flew more than 1 s 56 times. Pure's flew that long once.
- **Respawns.** A long flight lands off the line or leaves the road. In 64 races, Pulse's
  craft were put back 58 times: 30 times `Airborne`, 28 times `ResetZone`. Pure's craft were
  put back 0 times.
- **Traced example** (seed 8, slot 5, lap 1). The craft takes the crest at sample 681 at
  126 u/s and flies 4 s, with 21 wall-contact ticks on the way down. It is put back at
  sample 549.
- **No other Pure circuit puts Pulse's craft back.** On the 16-seed boards, Citta Nuova had
  11 respawns with Pulse's craft and every other Pure circuit 0. Pure's craft had 1, on
  Chenghou Project.
- **Speed against craft, at matched take-off speed** (8 seeds, all seven opponents, flights of
  0.3 s or more off the three crests). Mean flight time is within 0.15 s between the two
  crafts in every shared bucket. Pulse's share of flights over 1 s climbs with speed: at
  the last crest, 0.09 at 105-120 u/s, 0.36 at 120-140 and 0.49 above 140. Pure's craft
  rarely reach those speeds. A smaller craft-side share remains: at 105-120 u/s, Pulse's
  long share is 0.09-0.13 on two crests against Pure's 0.00-0.01. It is not separated
  further.

  | crest | take-off u/s | Pulse: n, long share, mean flight s | Pure: n, long share, mean flight s |
  | --- | --- | --- | --- |
  | 650 | 90-105 | 47, 0.02, 0.75 | 118, 0.01, 0.66 |
  | 650 | 105-120 | 84, 0.13, 0.87 | 13, 0.00, 0.81 |
  | 650 | 120-140 | 81, 0.15, 0.92 | none |
  | 950 | 90-105 | 11, 0.00, 0.48 | 210, 0.00, 0.50 |
  | 950 | 105-120 | 35, 0.03, 0.64 | 37, 0.00, 0.59 |
  | 1250 | 90-105 | 14, 0.00, 0.56 | 38, 0.00, 0.41 |
  | 1250 | 105-120 | 56, 0.09, 0.67 | 85, 0.01, 0.63 |
  | 1250 | 120-140 | 77, 0.36, 0.87 | 2, 0.00, 0.87 |
  | 1250 | above 140 | 61, 0.49, 1.08 | none |

**Speed is the lever.** A Novice field flies at skill 1.0 and laps 39.1 s against Elite's
37.7 s. In the same 64 seeds it loses 11.1 to walls in the slalom (Elite 13.0) and 4.2 to
contact there (Elite 5.2), with 45 respawns. Rest-of-lap contact is 6.3. Pure's craft have
no difficulty in a Single Race, so their Novice rows equal their Elite rows.

**Not the cause:**

- **Reading Pure's per-point bytes with Pulse's meaning.** Pure's circuits author `+0x66` on
  every point with values from 0 to 255. About 200 to 290 samples a circuit are below 35, and
  on Sinucit 3,584 of 5,552. Every Pulse circuit except `06_Track` holds one value of 35 or more throughout ([track.md](../formats/track.md) census). But
  Pure's own `Ai_Update` applies the same floor with the same quadratic
  ([psp-pure-usa/ai-controls.md](../ghidra/functions/psp-pure-usa/ai-controls.md), step 11).
  Pulse's driver therefore reads Pure's bytes as Pure's driver does. In the slalom, thrust
  never reached 100 in any traced tick. The lane band bytes are the disabled
  `0xff`/`0x00` on every Pure point.
- **The circuit's speed tweak.** Pure's `stats.xml` PHANTOM tweak on Citta Nuova is 0.67.
  Blue Ridge's is 0.63 and Modesto's 0.68, so Pure did not author Citta Nuova as a slower
  circuit for its own driver.

**Not fixed.** The two-title race exists only in this engine. Pulse's driver was never meant
for Pure's circuits, and the original has no law that slows an opponent for a crest. Any cap
here would be a fitted term, so none is added.

### This project's driver does not push a craft nose to tail (2026-12-12)

**Two rules, both read off the contact the race already resolves** (`Race::resolve_craft_pairs`
calls `oag_ai::Driver::feel_craft_contact` on both craft of every resolved pair, with the
pair's midpoint `oag_physics::pair::PairContact::point`, the point the original's kind-`1`
record carries). Neither has a fitted number; the original driver and the player's craft
are not touched.

1. **The contact push, ported from the original** ([The two rules](#the-two-rules-what-keeps-the-originals-craft-apart),
   rule 1; `Ai_PlanLane`, confidence 92): each contact adds `0.2` away from the point
   (`dot(left, point - position) >= 0` pushes right), clamped to `[-2, 2]`, times `0.95` every
   drive. It reaches the lateral sum `Driver::drift` steers by, in the same fraction-of-the-room
   units as the social lean (`Driver::contact_push`), through the original's lane ring
   ([below](#the-push-reaches-the-aim-through-the-originals-lane-ring-2026-12-12)).
2. **A nose in a craft is a full lift (ours).** A contact whose point lies in front of the
   craft's centre and within its collision half-width across (`pair::half_extents`) sets
   `Driver::nose_contact`; the next drive's `caution` returns `0`, whatever the personality and
   the closing speed, and clears it. The original has no such rule.

**Why the old reading missed it.** A rival 9 to 10.5 units dead ahead is filed `alongside`
(16 along, 12 across), `caution` reads only `ahead` and gates on closing, and the pair resolver
holds the closing speed near zero while the hulls touch; `social`'s contact floor has no side
for a rival dead astern on a straight. A geometric test in `field_for` does not work either:
`Race::step_opponents` steps each craft inside its slot loop, so a higher slot sees a lower
slot already moved this tick (2.2 units at 133 u/s), and a touching pair reads 10.7 to 11.5
units apart along the follower's nose against a box reach of 9.75. The contact record is the
signal that holds whatever the slot order.

**Before and after** (`recommit_board`, `OAG_AI=ours OAG_WEAPONS=off OAG_CONTACTS=1
OAG_NO_LONE=1`, PHANTOM and RAPIER, seeds 1-16, field only, the player parked). Contact loss
is per craft per race, eliminations summed over the 16 races; shield is the mean pool at the
last lap's end (per lap) and when the run stops (end of run), kept apart:

| circuit | class | difficulty | contact loss per craft | eliminations | wall ticks per race | mean lap (s) | shield per lap (last lap) | shield end of run |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| pulse/01_Track | PHANTOM | elite | 10.8 to 2.6 | 0 to 0 | 135 to 146 | 24.01 to 24.01 | 87.2 to 94.5 | 86.5 to 94.2 |
| pulse/01_Track | PHANTOM | novice | 16.8 to 4.7 | 0 to 0 | 664 to 748 | 29.57 to 29.67 | 114.0 to 124.3 | 111.0 to 121.7 |
| pulse/01_Track | RAPIER | elite | 7.8 to 2.3 | 0 to 0 | 50 to 91 | 26.65 to 26.69 | 86.0 to 90.3 | 85.8 to 90.2 |
| pulse/01_Track | RAPIER | novice | 10.8 to 4.1 | 0 to 0 | 428 to 479 | 31.87 to 31.90 | 124.7 to 130.5 | 122.9 to 128.9 |
| pulse/05_Track | PHANTOM | elite | 5.2 to 2.5 | 0 to 0 | 75 to 95 | 24.62 to 24.69 | 88.8 to 90.9 | 88.0 to 89.9 |
| pulse/05_Track | PHANTOM | novice | 7.6 to 3.0 | 0 to 0 | 105 to 137 | 28.95 to 28.98 | 132.6 to 136.6 | 132.4 to 136.4 |
| pulse/05_Track | RAPIER | elite | 3.4 to 1.7 | 1 to 0 | 47 to 57 | 28.30 to 28.45 | 87.5 to 90.5 | 85.5 to 89.5 |
| pulse/05_Track | RAPIER | novice | 8.7 to 3.0 | 0 to 0 | 149 to 180 | 31.53 to 31.59 | 131.2 to 136.4 | 131.2 to 136.3 |
| pure/sebenco | PHANTOM | elite | 35.6 to 5.6 | 8 to 0 | 30 to 34 | 41.70 to 41.35 | 64.9 to 86.8 | 56.8 to 84.3 |
| pure/sebenco | PHANTOM | novice | 26.5 to 5.7 | 2 to 0 | 310 to 361 | 56.54 to 56.16 | 111.2 to 128.8 | 112.9 to 133.4 |
| pure/sebenco | RAPIER | elite | 27.5 to 4.4 | 4 to 0 | 38 to 35 | 41.34 to 41.16 | 72.6 to 92.3 | 68.6 to 91.1 |
| pure/sebenco | RAPIER | novice | 38.6 to 5.3 | 7 to 0 | 281 to 371 | 55.37 to 54.91 | 108.8 to 134.8 | 101.1 to 134.0 |

**The `pure/sebenco` rows predate ADR-0113** (read 2026-12-14). They flew Pulse craft under
Pure's craft-body laws; since `1d857d291` the craft fly their own title's. Under the same
command this driver's Sebenco wall ticks read 102 (PHANTOM Elite), 978 (PHANTOM Novice), 41
(RAPIER Elite, within spread of 35) and 709 (RAPIER Novice); PHANTOM laps are 43.98 and 57.75 s, shield per lap
(last lap) 77.2 and 120.0, end of run 77.8 and 124.3. The rise is the craft laws, not the
driver: with Pure's `CraftLaws` put back at that commit the rows are 34 and 361 again, and at
Novice the doubled engine output is the necessary term (288 without it). The Pulse circuits'
rows do not move (`01_Track` PHANTOM 146 and 748 on main). Contact loss per craft on Sebenco
moved too: PHANTOM 5.6 to 9.2 (Elite) and 5.7 to 8.5 (Novice), RAPIER 4.4 to 6.1 and 5.3 to
6.9, so the Sebenco figures in this table's contact column are stale with it.

The share of contact loss in episodes of 60 ticks or more falls from 0.51-0.62 to 0.00-0.02 on
the two Pulse circuits and from 0.85-0.89 to 0.31 on Sebenco Climb. Each rule alone (same
board): the lift alone takes contact loss down 26 to 61 % with wall ticks unchanged, but laps on
`01_Track` 2.5 to 3.6 standard errors slower and the follower still sits on the leader's tail
(a Sebenco pair touched on and off for 2,800 ticks); the push alone takes it down 35 to 78 %,
with more wall ticks than both together.

**Cost: more wall ticks.** Up in 11 of 12 cells, each within 0.7 to 2.5 standard errors
(`01_Track` RAPIER Elite 50 to 91); wall-charged shield rises 0.03 to 1.3 per craft against
contact savings of 1.7 to 33. On the two Pulse circuits the extra ticks mostly fall within 180
ticks after the same craft's last craft contact (`recommit_board`'s `wall after contact`, for
example `01_Track` RAPIER Elite 21 to 61); on Sebenco Climb's Novice rows they do not (the
laps there got faster). The likely reason: ours moves the aim point at once, where the
original's push moves the lane target, which reaches the path only through the lane ring
(slots of 1/4000 of the lap, appended 80 slots ahead, rate-limited at `0.001` lane units a
slot squared; [ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md)). That
delivery is ported in [the next section](#the-push-reaches-the-aim-through-the-originals-lane-ring-2026-12-12). Removing `CONTACT_FLOOR` (the chosen floor this push makes
redundant in principle) moved nothing outside seed spread, and it stays.

**Matrix** (`recommit_board`, VENOM, weapons as raced, Elite and Novice, field and lone):
- 2048 `cathedral` (8 seeds), ours: field wall ticks 943 to 658 (Elite), 53 to 40 (Novice);
  contact loss 14.2 to 7.7 and 16.9 to 7.5.
- Omega `park` (4 seeds), ours: Elite field wall ticks 20 to 26, wall-charged shield 0.8 to
  1.1, eliminations 11 to 5; Novice unchanged within a tick.
- Lone rows are bit for bit unchanged (no contact).
- The original driver's rows (`OAG_AI=original`) are bit for bit unchanged on Pulse `01_Track`
  and `05_Track`, `cathedral` and `park`.

**Head to head** (`ai_head_to_head_board`, weapons on, 16 seeds, this project's driver;
craft contact ticks, then contact shield lost per craft):

| circuit | class | craft ticks | craft lost | eliminations | respawns | wall lost |
| --- | --- | --- | --- | --- | --- | --- |
| Pulse `01_Track` | PHANTOM | 2893 to 730 | 21.6 to 8.7 | 12 to 4 | 0 to 0 | 10.3 to 11.4 |
| Pulse `01_Track` | VENOM | 2822 to 613 | 11.4 to 5.7 | 6 to 3 | 0 to 0 | 3.3 to 3.4 |
| Pulse `05_Track` | PHANTOM | 1746 to 442 | 13.9 to 6.9 | 4 to 1 | 20 to 38 | 5.2 to 6.8 |
| Pulse `05_Track` | VENOM | 2354 to 429 | 9.6 to 4.4 | 1 to 1 | 11 to 4 | 1.5 to 1.3 |
| Pulse `13_Track` | PHANTOM | 5543 to 1361 | 40.4 to 10.8 | 17 to 1 | 0 to 1 | 3.8 to 4.8 |
| Pulse `13_Track` | VENOM | 4121 to 761 | 17.4 to 6.5 | 2 to 0 | 2 to 2 | 3.3 to 3.0 |
| Pulse `16_Track` | PHANTOM | 4656 to 1307 | 27.4 to 11.0 | 16 to 10 | 0 to 0 | 6.1 to 7.3 |
| Pulse `16_Track` | VENOM | 2895 to 670 | 11.3 to 6.8 | 9 to 6 | 0 to 0 | 2.5 to 2.8 |
| Pure Sebenco Climb | PHANTOM | 10547 to 2678 | 54.9 to 12.6 | 13 to 0 | 0 to 0 | 2.7 to 3.0 |
| Pure Sebenco Climb | VENOM | 5255 to 2780 | 21.3 to 11.7 | 10 to 5 | 0 to 0 | 2.1 to 2.6 |
| Pure Blue Ridge | PHANTOM | 8018 to 2622 | 40.8 to 12.4 | 18 to 2 | 0 to 0 | 3.2 to 3.6 |
| Pure Blue Ridge | VENOM | 3902 to 1875 | 16.1 to 10.5 | 5 to 4 | 0 to 0 | 7.7 to 7.3 |
| 2048 `cathedral` | PHANTOM | 2623 to 1169 | 23.2 to 11.0 | 2 to 2 | 1 to 1 | 30.7 to 29.8 |
| 2048 `cathedral` | VENOM | 2795 to 1159 | 16.3 to 8.8 | 3 to 2 | 3 to 1 | 17.3 to 16.6 |

Our driver's contact column now sits at or under the original's on the same board (`01_Track`
VENOM, the original: 1283 ticks, 11.0 lost). `05_Track` PHANTOM respawns 20 to 38 (the
weaponless board's `05_Track` rows: PHANTOM Elite 22 to 29, RAPIER Elite 107 to 111) are split
by cause in [the next section](#the-push-reaches-the-aim-through-the-originals-lane-ring-2026-12-12).

**Pinned** by `ai_nose_to_tail_ground_truth` (`oag-raceplay`, Pulse PSP Single
Race at VENOM Novice, seed 3, weapons off: a follower forced onto a leader's tail feels the contact at its nose, the two
pushes part, and in a second the follower is 1.2 units off its line against the same
placement with the contact forgotten, the push arriving through the lane ring)
and `oag-ai`'s `driver::tests::contact_tests`.

**2048 and Omega: checked, applies.** The rules read only the resolved pair, which every
title's race runs; same-title 2048 and Omega rows above.

### The push reaches the aim through the original's lane ring (2026-12-12)

**The law** (`Ai_PlanLane` and the ring, [ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md#ai_planlane-0x08854e7c-which-lane),
confidence 80): the original adds the contact push to the lane *target*; the lane it steers
along is a ring of 80 slots of `1/4000` lap ahead of the craft, appended toward the target at a
rate-limited lateral velocity (`0.0009` to speed up, `0.001` to brake, `0.0011` to reverse, a cap
of `0.015` lane units a slot), and read at the lookahead sample's progress. So a push shows first
at the ring's far end and reaches the aim only as the craft travels toward those slots.

**Ours now does the same** (`oag_ai::ContactLane`, in `Driver::contact_lane`): the ring and its
fill are the original driver's own (`oag_ai::original::Ring`, `Ring::fill_toward`, which
`Planner::fill` now calls), at Pulse's `RING_RATE` on every title. The target is the push alone,
clamped to `[-1, 1]` (this driver picks its line by its own terms). Each drive advances the ring
to the craft's lap fraction on its current line and fills it; `drift` reads it at the aim's lap
fraction where it used to add the push at once. The ring stays idle (delivers nothing, is not
hashed) until the first push, starts as a ring that has planned the line its whole length, is
re-keyed when the driver changes line (a route line's progress is not the ring line's) and is
cleared by a respawn and by `attend`. At two slots a tick (a 33 s lap) a push felt with the aim 40
slots ahead first reaches it about 20 ticks later, by which time the push has decayed to about a
third. `World` grows 352 bytes a ship.

**Before and after** (`recommit_board`, `OAG_AI=ours OAG_WEAPONS=off OAG_CONTACTS=1
OAG_NO_LONE=1`, seeds 1-48, field only, the player parked). Each cell reads main before the
push / the push applied at once / the push through the ring; wall ticks carry the standard
error. `wall after contact` is wall ticks within 60 ticks of the same craft's last craft contact.
Shield per lap (the last lap's end) and at the end of the run are kept apart:

| circuit | class | difficulty | wall ticks per race | wall after contact | contact loss per craft | mean lap (s) | shield per lap (last lap) | shield end of run |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| pulse/01_Track | PHANTOM | elite | 135 ± 7 / 153 / 150 ± 8 | 30 / 40 / 33 | 9.9 / 2.7 / 3.6 | 24.00 / 24.02 / 24.04 | 87.8 / 94.5 / 93.8 | 87.1 / 94.0 / 93.2 |
| pulse/01_Track | PHANTOM | novice | 656 ± 18 / 730 / 684 ± 20 | 89 / 80 / 62 | 16.0 / 4.9 / 6.1 | 29.59 / 29.65 / 29.66 | 115.2 / 124.4 / 124.0 | 112.0 / 121.9 / 121.4 |
| pulse/01_Track | RAPIER | elite | 45 ± 4 / 76 / 47 ± 3 | 15 / 32 / 13 | 7.1 / 2.0 / 2.8 | 26.64 / 26.67 / 26.68 | 87.0 / 91.2 / 90.8 | 86.8 / 91.2 / 90.7 |
| pulse/01_Track | RAPIER | novice | 454 ± 16 / 487 / 476 ± 15 | 62 / 67 / 57 | 10.3 / 3.9 / 4.9 | 31.89 / 31.93 / 31.98 | 125.1 / 130.6 / 129.8 | 123.0 / 128.8 / 128.0 |
| pulse/05_Track | PHANTOM | elite | 83 ± 6 / 90 / 67 ± 5 | 12 / 16 / 8 | 4.8 / 2.3 / 2.3 | 24.64 / 24.66 / 24.60 | 88.9 / 90.7 / 92.1 | 87.7 / 89.8 / 91.1 |
| pulse/05_Track | PHANTOM | novice | 119 ± 11 / 133 / 122 ± 10 | 10 / 10 / 7 | 6.7 / 2.7 / 3.1 | 28.81 / 28.85 / 28.83 | 133.2 / 137.0 / 136.6 | 133.0 / 136.7 / 136.4 |
| pulse/05_Track | RAPIER | elite | 64 ± 11 / 54 / 45 ± 5 | 7 / 5 / 3 | 3.2 / 1.5 / 1.8 | 28.28 / 28.34 / 28.23 | 88.9 / 90.9 / 91.6 | 87.0 / 89.9 / 90.7 |
| pulse/05_Track | RAPIER | novice | 150 ± 10 / 156 / 141 ± 10 | 22 / 25 / 13 | 7.3 / 3.0 / 3.3 | 31.52 / 31.55 / 31.54 | 132.7 / 136.6 / 136.6 | 132.6 / 136.6 / 136.5 |
| pure/sebenco | PHANTOM | elite | 34 ± 3 / 41 / 42 ± 3 | 5 / 6 / 5 | 33.7 / 4.9 / 6.4 | 41.63 / 41.32 / 41.38 | 66.8 / 89.1 / 87.5 | 60.3 / 86.9 / 85.4 |
| pure/sebenco | PHANTOM | novice | 311 ± 21 / 359 / 361 ± 23 | 5 / 5 / 6 | 26.8 / 5.4 / 6.8 | 56.52 / 56.20 / 56.30 | 112.4 / 130.0 / 128.3 | 112.5 / 133.7 / 132.2 |
| pure/sebenco | RAPIER | elite | 29 ± 4 / 33 / 36 ± 3 | 7 / 4 / 6 | 23.7 / 4.7 / 5.2 | 41.32 / 41.18 / 41.20 | 75.4 / 92.3 / 91.6 | 73.1 / 91.2 / 90.3 |
| pure/sebenco | RAPIER | novice | 296 ± 20 / 366 / 370 ± 22 | 14 / 12 / 10 | 28.5 / 5.0 / 6.4 | 55.22 / 54.92 / 55.09 | 114.5 / 135.0 / 133.7 | 111.2 / 134.4 / 132.9 |

**What it settles.**
- **The walls within 60 ticks of a contact are back to the pre-push level in every cell** (the
  `wall after contact` column), and contact loss keeps 82 to 100 % of the push's reduction.
  The ring delivers 20 to 40 ticks after the contact, so the same count over 180 ticks
  (`OAG_WALL_AFTER=180`, 48 seeds) is the fairer one. Read pre-push / push at once / ring, it
  gives: `01_Track` PHANTOM Elite 43 / 60 / 55, so part of that cell's residue still follows a
  contact, landing later. `01_Track` PHANTOM Novice reads 127 / 146 / 121. Sebenco Novice reads
  21 / 22 / 27 (PHANTOM) and 35 / 34 / 33 (RAPIER), a small share of walls in the 300s, so that
  residue is not contact-following.
- **Total wall ticks** come back within a standard error of the pre-push level on `05_Track`
  (all four cells; three below it, PHANTOM Novice 122 against 119 ± 11) and `01_Track` RAPIER
  Elite (75.6 to 46.7, pre-push 45.2). On `01_Track` Novice PHANTOM gives back 46 of the push's
  74 extra ticks and RAPIER 11 of 33 (1.5 and 1.4 standard errors over pre-push).
  `01_Track` PHANTOM Elite and all four Sebenco Climb cells do not move against the push
  applied at once.
- **On Sebenco Climb the excess that remains does not follow contacts.** On Novice (48 seeds) the
  lift alone leaves walls at 313 (PHANTOM) and 316 (RAPIER), the push alone (through the ring)
  at 325 and 334, and both together at 359-370, with or without the ring; pre-push reads 311 and
  296. Contact loss falls 27 to 13 with either rule and to 5-7 with both. So the walls rise as
  contact falls, not where a push lands: craft that no longer bump each other take the climb
  faster (laps 0.22 and 0.13 s quicker than pre-push) and meet the climb's own wall problem
  ([below](#sebenco-climb-is-slow-for-another-reason-the-climb-pulls-the-craft-wide-2026-12-10)).
  Retuning the push to hide that would be a fitted term; it is left.
- **No fitted term on the push's path.** The original's: `0.2` a contact, the `[-2, 2]` clamp,
  `0.95` a tick, the `[-1, 1]` target clamp, the 80 slots of `1/4000` lap and the fill's
  `0.001` rate. Ours and older than this change: the lane unit in world units (the room on that
  side times `Tuning::corridor_use` times `Personality::width`, which every term of `drift`
  shares), reading at the aim's lookahead (`look`), and the nose lift, which has no number.

**Respawns on `05_Track`.** By cause, with how many came within 180 ticks of that craft's last
craft contact (`recommit_board`'s and `ai_head_to_head_board`'s `RESPAWN`/`RESPAWNS` lines):
- Head to head, PHANTOM, 16 seeds, weapons on: 20 before the push (19 `ResetZone`, 1 `Cage`;
  4 after a contact), 38 with it at once (29 and 9; 6), 28 through the ring (25 and 3; 5).
- The weaponless board, PHANTOM Elite: on seeds 1-16, 22 before (17 `ResetZone`, 5 `Cage`; 6
  after a contact), 29 with the push at once (23 and 6; 1), 23 through the ring (19 and 4; 4).
  On seeds 1-48 the rise is gone: 127, 114 and 102 (`Cage` 41, 32 and 36), so 22 to 29 was seed
  spread.
- So neither rise follows contacts: the head-to-head push at once added `Cage` rescues (1 to 9),
  which the ring takes back to 3, and `ResetZone` moves within seed spread.

**Matrix.** The original driver's rows (`OAG_AI=original`, weapons as raced; Pulse `05_Track`
and `01_Track` 4 seeds, `cathedral` 8, `park` 4) are bit for bit unchanged, so is the
regression gate (`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`,
all twelve clean). Ours, weapons as raced: 2048 `cathedral` Elite field wall ticks 658 to 527,
Novice 40 to 41; Omega `park` (16 seeds) Elite 40.8 ± 8.7 to 38.6 ± 8.4, Novice 8.2 to 8.6.

**Re-measured against main on 2026-12-13** (`recommit_board`, `OAG_AI=ours OAG_WEAPONS=off
OAG_CONTACTS=1 OAG_NO_LONE=1 OAG_SEEDS=16`, field only), after 65 commits of main, the ring
with [the put-back stagger](#a-put-back-does-not-replay-a-miss-2026-12-13). Each cell reads
main (the push applied at once) / the ring. Sebenco and `01_Track` Novice read far above the
48-seed table: main moved, and these are the numbers to compare. The board's 16,000 ticks run
past the finish, where every rival reads at a gap near zero (`RaceSim::field_for`, below), on
both sides alike; per-lap shield is the last lap's end, end of run is the window's.

| circuit | class | difficulty | wall ticks per race | wall after contact | contact loss per craft | mean lap (s) | shield per lap (last lap) | shield end of run |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| pulse/01_Track | PHANTOM | elite | 146 ± 10 / 159 ± 12 (+0.8 se) | 33 / 39 | 2.6 / 3.9 | 24.01 / 24.07 | 94.5 / 93.4 | 94.2 / 93.0 |
| pulse/01_Track | PHANTOM | novice | 748 ± 35 / 688 ± 27 (-1.4 se) | 81 / 44 | 4.7 / 5.9 | 29.67 / 29.69 | 124.3 / 124.3 | 121.7 / 121.7 |
| pulse/01_Track | RAPIER | elite | 91 ± 15 / 49 ± 6 (-2.6 se) | 45 / 17 | 2.3 / 3.0 | 26.69 / 26.71 | 90.3 / 90.3 | 90.2 / 90.2 |
| pulse/01_Track | RAPIER | novice | 479 ± 27 / 458 ± 28 (-0.5 se) | 70 / 56 | 4.1 / 4.7 | 31.90 / 31.94 | 130.5 / 129.9 | 128.9 / 128.2 |
| pulse/05_Track | PHANTOM | elite | 95 ± 16 / 65 ± 9 (-1.7 se) | 18 / 6 | 2.5 / 2.4 | 24.69 / 24.65 | 90.9 / 92.0 | 89.9 / 91.2 |
| pulse/05_Track | PHANTOM | novice | 137 ± 15 / 109 ± 14 (-1.4 se) | 12 / 6 | 3.0 / 3.7 | 28.98 / 28.96 | 136.6 / 136.3 | 136.4 / 136.1 |
| pulse/05_Track | RAPIER | elite | 57 ± 10 / 36 ± 7 (-1.7 se) | 7 / 2 | 1.7 / 2.0 | 28.45 / 28.26 | 90.5 / 90.1 | 89.5 / 89.6 |
| pulse/05_Track | RAPIER | novice | 180 ± 18 / 141 ± 18 (-1.5 se) | 27 / 7 | 3.0 / 3.3 | 31.59 / 31.56 | 136.4 / 136.8 | 136.3 / 136.7 |
| pure/sebenco | PHANTOM | elite | 102 ± 15 / 105 ± 10 (+0.2 se) | 3 / 4 | 9.2 / 13.1 | 43.98 / 44.06 | 77.2 / 73.4 | 77.8 / 74.6 |
| pure/sebenco | PHANTOM | novice | 978 ± 50 / 1047 ± 57 (+0.9 se) | 24 / 18 | 8.5 / 11.4 | 57.75 / 58.05 | 120.0 / 117.3 | 124.3 / 120.8 |
| pure/sebenco | RAPIER | elite | 41 ± 8 / 39 ± 7 (-0.2 se) | 4 / 3 | 6.1 / 7.3 | 41.99 / 42.05 | 84.6 / 84.8 | 81.4 / 82.1 |
| pure/sebenco | RAPIER | novice | 709 ± 63 / 707 ± 59 (-0.0 se) | 12 / 9 | 6.9 / 9.5 | 56.25 / 56.39 | 129.9 / 127.5 | 129.2 / 126.5 |
| omega/park | PHANTOM | elite | 381 ± 29 / 360 ± 26 (-0.5 se) | 60 / 45 | 2.4 / 2.6 | 44.19 / 44.17 | 68.1 / 68.5 | 67.7 / 68.0 |
| omega/park | PHANTOM | novice | 357 ± 42 / 336 ± 32 (-0.4 se) | 40 / 39 | 2.6 / 2.6 | 48.92 / 48.94 | 127.1 / 128.1 | 126.7 / 127.7 |
| omega/park | RAPIER | elite | 83 ± 12 / 88 ± 16 (+0.3 se) | 12 / 5 | 2.0 / 2.3 | 51.82 / 51.85 | 77.2 / 76.0 | 77.0 / 75.8 |
| omega/park | RAPIER | novice | 81 ± 10 / 70 ± 16 (-0.6 se) | 12 / 6 | 2.6 / 2.5 | 57.99 / 57.93 | 133.8 / 134.1 | 133.4 / 133.8 |

- **Walls hold, on the ring alone too**: at or below main in 12 of 16 cells, by 1.4 to 2.6
  standard errors on `05_Track` and `01_Track` RAPIER Elite. Without the stagger `05_Track`
  RAPIER Elite reads 46 ± 9 (-0.8 se) and PHANTOM Elite 64 ± 9; the rest is unchanged. The four above it are within a standard error
  (`01_Track` PHANTOM Elite +0.8, Sebenco PHANTOM +0.2 and +0.9, park RAPIER Elite +0.3).
  Walls within 60 ticks of a contact fall in 14 of 16 cells.
- **Contact loss rises in 13 of 16 cells**: a delayed push separates craft later. On
  Pulse and park it stays within 2.0 to 5.9 per craft (`01_Track` PHANTOM Elite 2.6 to 3.9,
  +2.5 se). **On Sebenco it costs contact**: 7.3 to 13.1 against main's 6.1 to 9.2, +2.7 to
  +3.8 se in three cells (RAPIER Elite +1.6), and the end-of-run shield falls 2.7 to 3.5 per
  craft (-1.7 to -2.9 se) where walls do not move. The 2 to 6 band of the 48-seed table
  predates ADR-0113 (Pulse craft on Pure's track fly Pulse's laws), which moved main's own
  Sebenco walls and contact; judged against current main on the same seeds, as here.
- So the rows move both ways only across measures, walls down and contact up, which is the
  ring's delay. The terms on the push path were audited in the 48-seed run (no fitted term);
  none was retuned.

**Split with the push off (2026-12-13).** The same board with the contact push held at zero
(a scratch build adding nothing in `Driver::feel_craft_contact`), on current main and on the
ring branch: the two read the same to the bit in 14 of 16 cells, and `05_Track` Elite differs
only by the put-back stagger, so with nothing to carry the ring changes nothing. Below, no push
(current main) / main with its push applied at once / the ring at the branch head, which adds
the finished field's live fix (it moves every cell by under half a standard error). "Ring
keeps" is how much of the push's own contact reduction the ring keeps, given only where the
push moves contact by a unit or more. Main moved only in weapon code between the push-on and
push-off builds, and the board flies weapons off.

| circuit | class | difficulty | contact loss per craft, no push / main / ring | ring keeps | wall ticks per race, no push / main / ring | shield per lap (last lap), no push / main / ring | shield end of run, no push / main / ring |
| --- | --- | --- | --- | --- | --- | --- | --- |
| pulse/01_Track | PHANTOM | elite | 8.0 / 2.6 / 3.8 | 79 % | 114 / 146 / 150 | 89.6 / 94.5 / 93.4 | 89.1 / 94.2 / 93.3 |
| pulse/01_Track | PHANTOM | novice | 9.1 / 4.7 / 5.6 | 80 % | 645 / 748 / 696 | 121.3 / 124.3 / 124.3 | 118.8 / 121.7 / 121.8 |
| pulse/01_Track | RAPIER | elite | 5.5 / 2.3 / 3.0 | 80 % | 50 / 91 / 48 | 87.5 / 90.3 / 90.3 | 87.4 / 90.2 / 90.3 |
| pulse/01_Track | RAPIER | novice | 8.0 / 4.1 / 4.7 | 86 % | 430 / 479 / 457 | 127.8 / 130.5 / 129.9 | 126.1 / 128.9 / 128.3 |
| pulse/05_Track | PHANTOM | elite | 3.0 / 2.5 / 2.3 | - | 69 / 95 / 61 | 90.4 / 90.9 / 92.0 | 89.1 / 89.9 / 91.5 |
| pulse/05_Track | PHANTOM | novice | 3.6 / 3.0 / 3.6 | - | 99 / 137 / 109 | 136.5 / 136.6 / 136.3 | 136.3 / 136.4 / 136.1 |
| pulse/05_Track | RAPIER | elite | 2.1 / 1.7 / 1.9 | - | 52 / 57 / 32 | 91.0 / 90.5 / 90.1 | 88.8 / 89.5 / 89.5 |
| pulse/05_Track | RAPIER | novice | 4.4 / 3.0 / 3.3 | 79 % | 135 / 180 / 140 | 135.6 / 136.4 / 136.8 | 135.6 / 136.3 / 136.8 |
| pure/sebenco | PHANTOM | elite | 49.8 / 9.2 / 13.2 | 90 % | 57 / 102 / 100 | 56.1 / 77.2 / 73.6 | 43.3 / 77.8 / 74.6 |
| pure/sebenco | PHANTOM | novice | 32.1 / 8.5 / 11.3 | 88 % | 902 / 978 / 1053 | 111.1 / 120.0 / 117.3 | 101.3 / 124.3 / 120.8 |
| pure/sebenco | RAPIER | elite | 25.0 / 6.1 / 7.0 | 95 % | 22 / 41 / 40 | 70.3 / 84.6 / 84.9 | 66.4 / 81.4 / 82.1 |
| pure/sebenco | RAPIER | novice | 20.2 / 6.9 / 9.3 | 82 % | 699 / 709 / 707 | 118.9 / 129.9 / 127.8 | 115.9 / 129.2 / 126.9 |
| omega/park | PHANTOM | elite | 2.7 / 2.4 / 2.5 | - | 405 / 381 / 366 | 67.0 / 68.1 / 68.5 | 66.4 / 67.7 / 67.8 |
| omega/park | PHANTOM | novice | 3.4 / 2.6 / 2.6 | - | 335 / 357 / 339 | 127.2 / 127.1 / 128.1 | 126.8 / 126.7 / 127.7 |
| omega/park | RAPIER | elite | 2.3 / 2.0 / 2.3 | - | 64 / 83 / 89 | 76.5 / 77.2 / 76.0 | 76.4 / 77.0 / 75.7 |
| omega/park | RAPIER | novice | 3.1 / 2.6 / 2.5 | - | 68 / 81 / 70 | 133.9 / 133.8 / 134.1 | 133.2 / 133.4 / 133.8 |

- **Sebenco's contact is the push's to give, and the ring keeps 82 to 95 % of it.** With no
  push Sebenco loses 20 to 50 per craft to contact; main's push takes that to 6.1 to 9.2, the
  ring's to 7.0 to 13.2. So the ring's own share of the regression is +0.9 to +4.0 per craft
  (+1.2 to +4.2 se); the rest of Sebenco's distance above the 2 to 6 band is main's, already
  there with its push applied at once (the 65-commit drift, bisected separately).
- **The push raises walls; the ring gives much of that back.** No push is the lowest wall
  count in 12 of 16 cells. The ring is below main in 13 of 16 (`01_Track` RAPIER Elite 50 /
  91 / 48, `05_Track` RAPIER Elite 52 / 57 / 32); above it on `01_Track` PHANTOM Elite (+0.3
  se), park RAPIER Elite (+0.3 se) and Sebenco PHANTOM Novice (902 / 978 / 1,053, +1.0 se).
- **Shield**: on Sebenco the ring's end-of-run shield is 0.7 above to 3.5 below main's, and
  11 to 31 above no push.

**Pinned** by `oag-ai`'s `driver::tests::contact_tests::a_contact_push_reaches_the_aim_over_many_slots_never_in_one_tick`
(a push felt does not move the aim on that tick, first moves it about 18 ticks later, and never
by more than the ring's cap per slot travelled; reading the push at once in `drift` turns it
red) and `ai_nose_to_tail_ground_truth`.

**2048 and Omega: checked, applies.** The ring reads only the driver's own line and the
resolved pair, which every title's race runs; the `cathedral` and `park` rows above.

### Sebenco Climb is slow for another reason: the climb pulls the craft wide (2026-12-10)

Not fixed. Under Pulse handling an Elite craft laps Pure's Sebenco Climb at
1.12 to 1.21 of its reference against a class median of 1.05 to 1.09 (Ace:
1.05, in band). Located, confidence 75:

- Over line samples 1040-1110, a climbing left bend (craft forward.y 0.44 to
  0.55, about 26 degrees), the craft runs 6 to 7 units right of the line with
  the corridor's right bound 1.2 to 3.8 units out.
- The plan learner meets real wall contacts there (normal (-0.17, -0.41,
  0.90)) at 70 u/s as at 168, so contact is not speed-bound, and the slot's
  adapted hull plan lowers its ceilings to 50-85 at 1080-1104 until the craft
  crawls: it brakes from 110 to 37, and with the brake state falling off over
  about 56 ticks drops to 6.7 u/s at 1107, then takes about 230 ticks to reach
  77 again.
- The steering is not saturated: `max_turn_rate` is 1.71, the wanted rate is
  0.4 to 1.3 and the actual rate tracks it with a standing shortfall (below).
- Dividing by the distance in the craft's plane instead brought lone Sebenco
  laps from 48.6 to 44.8 s (VENOM) and 48.4 to 45.3 s (FLASH), but moved other
  circuits both ways. **The reading first given for this, that the pursuit
  "divides by the 3D distance and so under-turns on a climb", is wrong**; the
  next section has the corrected diagnosis.

#### The 3D distance is the law, and the rate loop's standing error is the cause (2026-12-11, `ai-planar-steering`)

**The distance.** Pure pursuit wants the chord to the aim point on the surface
the craft travels, unrolled. A road bending vertically through angle θ over arc
`s` has a 3D chord of `s (1 - θ²/24)`, within one per cent of the unrolled
distance at θ = 0.5 rad, and the 3D distance does not depend on the craft's
attitude. The distance in the craft's plane is the 3D distance times
`sqrt(1 - f²)` (`f = |to_aim . up| / |to_aim|`), so it raises the curvature by
`1 / (1 - f²)` wherever the aim leaves the craft's plane, and it moves with the
craft's pitch. On Sebenco's climb (samples 1000-1090, Pulse VENOM Elite, lone)
the craft is pitched 4 to 8.5 degrees nose-down against the road (`up . tangent`
0.07 to 0.15): `f` against the craft's up is 0.15 to 0.34, against the road's
normal 0.06 to 0.24, so about half of the "vertical aim" is attitude.
Confidence 80.

**No steering constant compensates for the 3D distance.** `f` measured per tick
on the twelve Pulse forward circuits (lone Ace VENOM): p95 0.11 to 0.48, the
planar boost p95 1.01 to 1.31.

| constant | set by | where | why it is not compensation |
|---|---|---|---|
| `look_speed` 0.35 to 0.30 | 42c4483bb | `13_Track`'s S-bend | `f` p95 0.18 there: a 1.6 % lookahead shrink at p95 against the step's ~10 % |
| `max_turn_rate` 1.8 | d27002a96 | `16_Track` | a permission clamp, its sweep flat from 1.6 to 2.2 |
| `rate_gain` 5.0, `trail_*` | 99ff6ded9, d46191c3f | the rate loop | act on the rate error, after the distance |
| `look_min`, `look_max` | 2d564c499 | none | never swept |
| `lateral_accel`, `curvature_span` | | | the speed target, not the steering |

**What holds the craft wide.** Over samples 990-1090 the wanted rate is 1.32 down
to 0.42 rad/s and the actual 1.18 to 0.39: a standing shortfall
`(wanted - actual) / wanted` of 0.11 to 0.12, the proportional loop's own error
(`command = rate_gain * error`, command 0.70 to 0.17). The velocity's own turn
rate in the road's plane matches `actual / v`; camber pulls inward (gravity
along the road's lateral axis -0.42 g); the offset is a steady +5.9 to +6.7
units for 100 samples. The planar boost on that stretch is 1.05 to 1.12, the size
of the shortfall: that is why it "fixed" Sebenco, and why it is itself a
compensation. **The shortfall is general**: median over turning ticks 0.123 on
Sebenco, 0.142 on Pulse `17_Track` reversed, 0.125 on Pure Zone 2; command per
rad/s 0.70 to 0.83, in the range of `pace::hull_yaw_ceiling`'s steady yaw per
unit of input. Confidence 75.

#### A circuit's noise is not its seed spread: plan learning is chaotic

The speed plan is learned by `Driver::default()` at race start, which the world
seed never touches, so seed-to-seed spread misses the plan's own variance. And
the plan's acceptance is a cliff: one wall tick in verification sends a hull to
`fallback_ring`. Pulse `07_Track` (lone Ace VENOM) under the planar distance
failed verification by one contact (lap 2,918 against 2,905 ticks) and drove the
reference at 0.657 share, 49.2 to 56.2 s, although its aim is barely vertical
(`f` p95 0.109); **the steering curvature times `1 - 1e-4`, a change with no
physics in it, fails the same verification (14 contacts)**, times `1 + 1e-4` and
`1 + 3e-4` stay clean.

So a before/after on the AI is judged against a **null-perturbation floor**: the
same tree with the steering curvature multiplied by `1 + ε`, ε in {0, ±1e-4,
±3e-4, 1e-5}, which re-rolls both the plan and the race. A row moved when
`|Δ| > 2 SE` and over one per cent, the noise being the population spread over
those six runs.

Planar distance against the 3D one on that floor (Pulse, Pure under both
handling sets, HD; Elite and Novice; lone VENOM both ways, field VENOM both
ways, lone FLASH; 30,000 ticks): Pulse 7 rows slower, 11 faster, 102 unmoved;
Pure (Pure handling) 2, 18, 76; Pure (Pulse handling) 7, 12, 77; HD 4, 5, 135.
Sebenco (Pulse handling, Elite) went 1.085 to 1.004 lone VENOM, 1.119 to 1.020
field; Chenghou Project went +3.3 to +5.3 per cent, Pulse `06_Track` +1.0 to
+2.5, HD `07_Track` +1.5 to +1.9. The planar distance is not wired.

Under Pure handling Sebenco is in band (1.09 to 1.10 Elite) against a reference
that shares its defect; the slow section there is 300-335, where the craft runs
21 to 31 units right of the line at 31 to 47 u/s with the aim point under 10
per cent vertical, so it is not the same cause.

#### The steering feeds the wanted rate forward through the hull's steady yaw

`Driver::steering` commands `wanted / yaw_ceiling + rate_gain * (wanted -
actual)`, clamped to ±1. `yaw_ceiling` is `pace::hull_yaw_ceiling`, the hull's
steady yaw at full lock, which the race already hands the driver
(`Context::yaw_ceiling`); without a hull there is no feed-forward. Nothing is
fitted and no gain moved. The proportional term now closes only what the hull
model misses.

**What it does to the rate loop.** Here is the median standing shortfall on
held turns, lone Elite VENOM, before and after:

| circuit | before | after |
|---|---|---|
| Pulse `05_Track` | 0.142 | 0.005 |
| HD `07_Track` | 0.108 | 0.000 |
| 2048 Zone 2 | 0.177 | 0.033 |
| 2048 arena | 0.182 | 0.090 |

On 2048 the steady yaw per unit of command, measured under the feed-forward,
is 0.80 to 0.89 rad/s against a ceiling of 0.867. So the ceiling holds there,
and the remainder on 2048 is turns that saturate the command. Overshoot past
115 % of the wanted rate stays under 3 per cent of turning ticks, and command
reversals do not increase. Confidence 75.

**Sebenco Climb** (Pure, Pulse handling, Elite):
- Lone VENOM: 1.085 to 1.008 of reference, which is 0.991 of the class median (was 1.032).
- Field VENOM: 1.119 to 1.019, which is 0.981 of the class median (was 1.044).
- The mean offset over samples 1000-1090: 6.67 to 4.48 units. Across the null perturbations it ranged 6.12 to 6.69 before and 4.47 to 5.03 after.
  Those figures were flown with Pure's craft laws under the Pulse handling. With Pulse craft
  flying Pulse's own laws on a Pure circuit
  ([ADR-0113](../architecture/adr/0113-a-cross-disc-race-flies-its-craft-by-the-crafts-title.md),
  2026-12-12) the six perturbations read 6.59 to 7.24 with the feed-forward and 7.57 to 8.78
  without, so `a_pulse_handled_elite_holds_its_line_up_sebenco_climbs_bend` bounds it at 7.4.
  Switching the laws back one at a time (grounded drag, engine doubling, bank-to-yaw) moves
  the unperturbed 6.96 to 4.15, 5.73 and 6.45; all three give 4.70.

`pure_race_ground_truth::a_pulse_handled_elite_holds_its_line_up_sebenco_climbs_bend`
holds it under 5.5.

**On the null-perturbation floor.** Faster, slower and unmoved rows per title:

| title | faster | slower | unmoved |
|---|---|---|---|
| Pulse | 101 | 2 | 17 |
| Pure (Pulse handling) | 80 | 2 | 14 |
| Pure (Pure handling) | 77 | 0 | 19 |
| HD | 91 | 0 | 53 |
| 2048 | 69 | 9 | 118 |
| Omega, Elite only, three perturbations | 49 | 3 | 47 |

The sixteen slower rows are 1.0 to 2.6 per cent. None loses time to the
steering. Each falls into one of two kinds.

- **A speed pad grazed.** The rows are Pulse `05_Track`, 2048 Zone 1 and Zone 2
  (VENOM and FLASH), 2048 tower, and Omega `25_Track` and `26_Track` (the Zone
  circuits re-shipped).
  - A craft that held a turn wide clipped pads authored beside the line, which
    pays a boost. On a flying lap, base against feed-forward, it took 2
    against 1 pads on Zone 1, 8 against 6 on Zone 2, and 15 against 13 on tower.
  - On `05_Track` the line crosses a pad's edge at 2.0 units, and the
    feed-forward craft passes at 1.9.
  - The loss sits in bins where the plan is the same for both, with boost-shaped
    speeds (169 against a flat 133 u/s on Zone 1).
- **A different plan.** The rows are Pure Vineta K Novice, Omega `03_Track`,
  2048 Moa Therma Novice, Vineta K reversed Novice, cathedral FLASH, and arena.
  - The plan learned with the feed-forward limits a section that the plan
    learned without it left faster. On `03_Track`, samples 200-265 were
    unlimited before, and the craft ran there up to five units outside the
    corridor at 112 to 124 u/s. Now they are limited from 120 down to 91, and
    the craft stays inside.
  - Moa Therma and Vineta K reversed lose 0.97 of 1.04 s and all of 0.68 s per
    lap in bins whose own plan differs between the laws.
  - On 2048 arena only 0.31 of 1.11 s sits in such bins. The rest is braking
    to the plan's approach into the 67 u/s corner at sample 3400, where the
    craft without the feed-forward ran past its target.

The lone Pulse board stays twelve of twelve clean. The two largest moves are
`07_Track` 49.1 to 44.0 s and `13_Track` 37.0 to 35.2 s per lap.

Coverage gaps: no Omega Novice, and Omega was run with three perturbations per
law.

#### A turn past a gap is not fed forward (2026-12-11)

**The law.** The feed-forward is withheld while any line sample from the craft's
to its aim point has no road under it (`Line::unsupported_between`), and while
the craft is off the ground (`ShipState::is_grounded`); the rate loop alone
steers there, as it does with no hull. The hull's steady yaw at full
lock is a rate held with grip, and a turn whose far end lies past a gap is not
one the craft holds on the ground. Nothing is fitted: the look distance, the
ceiling and the gain are the ones already in use. Confidence 70.

**What it fixes: `06_Track` PHANTOM (Ace, lone).** With the feed-forward on
everywhere, `ai_clean_lap_gate::track_06_phantom` failed: median 1602 ticks
against 1463 plus 90, runs 1678, 1438, 1649, 1599 and 1602. The trace, first of
the five adaptations of PHANTOM's hull plan, learning pass 1, second lap:

| sample | without feed-forward | with it |
|---|---|---|
| 1158-1167 | command 0.70, yaw rate 0.91-0.93 | command saturated at +1.0, yaw rate 0.92-0.98 |
| 1177-1195 | yaw rate within 0.08 rad/s of the wanted rate | yaw rate **leads** the wanted rate by 0.15-0.35 rad/s, command -1.0 (at 1186 wanted 0.456, actual 0.748) |
| lip, 1195 | aim offset 5.2, lateral -1.3, 213.5 u/s | aim offset 1.6, lateral -1.0, 213.8 u/s |
| 1255 (landing) | lateral -1.08 | lateral +0.56 |
| 1275 | lateral 3.73, no contact | lateral 4.73, **wall** |

After the landing the line runs along the right-hand edge, so a unit wider is a
wall. The fed-forward turn reached the lip at full lock that the loop alone had
already unwound, and the craft left the lip rotated against the landing. Then
the plan learner did the rest:
- the wall at 1275 (160 u/s) is `TooFast`, and its lowering window, which skips
  airborne ticks, reaches back over the flight into the run-up (1125-1275);
- five more walls at 1267-1229 take the run-up down to 27 u/s, where the craft
  falls into the gap (`Stalled`, `ShortOfTheLip`, 2.6 s in the air) and the run-up
  is held;
- every landing wall after that is `LandedLong`, which walks the held ceilings
  from 120 down to 69 (unresolved at 1230), then to 16 u/s in pass 2.

Without the feed-forward no failure fires anywhere in 1100-1300 on either lap.
Gating on ground contact alone (`ShipState::grounded`) could not close it,
because the overshoot happens on the ground, before the lip.

**With the law**, over the gate's five runs: the yaw rate leads the wanted rate
by at most 0.07 rad/s over 1177-1195, and the aim offset at the lip is 4.5-5.8.
The five adaptations make 450-720 lowerings (without the feed-forward 585-720,
with it ungated 450-1696), nothing is unresolved, and the verification laps run
1470-1476 ticks (without it 1495-1497). The gate's median is 1447.

**The gate, every row** (`ai_clean_lap_gate`'s nine-offset medians, same tree):
- against no feed-forward, 44 rows faster, 4 slower;
- against the ungated feed-forward, the law moves `06_Track` PHANTOM 1616 to
  1447 and `01_Track` PHANTOM 1286 to 1344 (no feed-forward 1507).

The slower rows are just as slow with the feed-forward ungated, so they are the
feed-forward's, not this law's:
- `01_Track` VENOM, +54. The best lap without the feed-forward carries a boost
  over 2100-2224, 245-290 u/s at full throttle in a class that runs 127 there.
  The feed-forward's laps run 126-127.
- `03_Track` FLASH, +35. Bins 380-410 and 1480-1510 run 144-149 u/s against
  175-195, in bins whose plan is unlimited in both: also a boost difference.
- `13_Track` PHANTOM, +44, bimodal (1716-1735 or 1884-1888, against 1838-1844).
  In a slow run the plan floors sample 1145 at 16 u/s. A learning lap met the
  wall there head-on and the contact tick read 4 u/s, the speed the wall left.
  `Lowering::Window`, which `SpeedPlan::adapt` uses, includes the failing tick, so
  the sample went to the floor. This is the trap `Lowering::FromTrough` exists
  for; adaptation does not use it.

**The null-perturbation matrix under the gap condition alone** (before the
ground term; the setup above, six perturbations, 2048 Elite four):

| title | faster | slower | unmoved |
|---|---|---|---|
| Pulse | 100 | 1 | 19 |
| 2048 Elite | 25 | 6 | 67 |

- Pulse's slower row is `05_Track` Elite lone VENOM, +1.2 %: the speed pad
  grazed at 2.0 against 1.9 units, explained above.
- 2048's six are rows the ungated feed-forward already had (pads grazed on
  Zone 1, Zone 2 and arena; cathedral's plan floor), plus arena FLASH at +1.1 %,
  inside the ungated feed-forward's noise.

**Two disc tests moved with the law.**
- `arena_beneath_ground_truth`'s `05_Track` witness: the VENOM field no longer
  goes under the line, so the witness is now FLASH, where slot 1 runs wide onto
  the road under the line at sample 470 on lap 4. That road is route 1's deck (2026-12-11:
  the craft scores 0.82 on route 1 and 46 on the ring, 43 units overhead). Under
  the re-commit's height score it is re-committed there rather than rescued, and
  the test now pins that.
- `split_screen_ground_truth::the_stored_name_is_the_tag_over_the_first_seats_craft`:
  on the default seed under this law seat 2's view never frames seat 1, so its
  tag never shows (sampled every 50 to 300 ticks from 60 to 6000). The test now
  pins `--seed 25`, where seat 1's craft is straight ahead of seat 2's camera at
  tick 600 and its tag (bounding box 441,461 to 496,474) sits whole inside the
  bottom region; 0.041 of the region moves against the 0.01 bound. Of seeds 1 to
  40, seeds 8, 25, 29, 36 and 37 frame the tag. Regions and bounds are unchanged,
  and dropping the name in `split_screen::name_first_seat` reads 0.0000.

**Why the craft must be on the ground too: 2048 `sol` Novice.** With the gap
condition alone, `sol_ground_truth::a_field_of_seven_laps_2048_sol_at_novice`
failed: slot 6 was put back at sample 3269-3274 ten times and never flew a lap
(respawns per craft 2, 0, 0, 3, 1, 10, 0). The jump is at 4390-4510 and the
landing at about 4512, after a speed pad at 4359. Once the aim cleared the gap
(aim sample 4508) the feed came back with the craft still in the air (feed
0.189), and the craft flew on past the landing at 179-186 u/s. The run after a
put-back is the same to the bit each time, so one miss from there repeats until
the craft is eliminated.
- The jump is marginal under every law. Without the feed-forward slot 6 misses
  it once from a normal lap (respawns 1, 0, 0, 1, 0, 1, 0), and the ungated
  feed-forward misses it twice. Both pass, because their put-back run lands.
- Two other laws were tried and dropped:
  - feeding the turn toward the line continued straight off the lip passed `sol`
    but brought `06_Track` PHANTOM back to a 1625-tick median;
  - feeding only a turn the craft is not already exceeding failed both.
- With the craft on the ground as well, `sol` Novice passes (respawns 3, 1, 0,
  8, 1, 2, 0: slot 4 still misses the jump six times before it lands one),
  `ai_clean_lap_gate` is 49/49, the Sebenco test reads 4.90 and the lone board
  stays twelve clean.
- While airborne the rate loop swings between full lock both ways under every
  law: the aim point slides across as the craft flies (offset -4.5 to +10 without
  the feed-forward). That is older than the feed-forward and still open.

**The matrix on the committed law** (gap and ground conditions). Base is the
same tree with the feed-forward off, which is the steering without it to the
bit. Six null perturbations per cell, Omega Elite three and Novice two; the slices and the 30,000
ticks are the ones above. A row moved when `|Δ| > 2 SE` and over one per cent.

| title, handling | level | faster | slower | unmoved |
|---|---|---|---|---|
| Pulse | Elite | 38 | 2 | 20 |
| Pulse | Novice | 60 | 0 | 0 |
| Pure, Pure handling | Elite | 39 | 0 | 9 |
| Pure, Pure handling | Novice | 34 | 0 | 14 |
| Pure, Pulse handling | Elite | 32 | 0 | 16 |
| Pure, Pulse handling | Novice | 40 | 2 | 6 |
| HD | Elite | 43 | 0 | 29 |
| HD | Novice | 50 | 0 | 22 |
| 2048 | Elite | 32 | 5 | 59 |
| 2048 | Novice | 43 | 3 | 50 |
| Omega | Elite | 50 | 4 | 45 |
| Omega | Novice | 63 | 0 | 36 |

2048 `sol`, lone VENOM and FLASH at both levels, flies no lap under any law
(hundreds of put-backs per run, the known loop above).

The slower rows and their causes:
- **The feed-forward's own rows, same size with it ungated.** These have the
  causes given above:
  - Pulse `05_Track` Elite lone VENOM, +1.1 %;
  - Pure Vineta K Novice under Pulse handling, lone +2.5 % and field +1.6 %;
  - 2048 Zone 1 VENOM +1.1 %, Zone 2 VENOM +1.1 % and FLASH +1.2 %;
  - 2048 cathedral FLASH +1.1 %, arena VENOM +1.8 % and Moa Therma Novice +1.1 %.
  - On arena VENOM, at 25-sample bins, the loss sits in 2675-3350, the
    approach to the corner at 3400.
- Omega `03_Track` lone VENOM +1.8 % (a different plan), and `25_Track` +1.8 %
  and `26_Track` +2.1 % (pads grazed), the same size ungated.
- **Omega subway, Elite lone VENOM, +1.1 %: a fork re-commit onto the wrong
  deck, not the steering.** Ungated it reads +0.9 %, inside its noise.
  - Its best lap is faster: 67.5 s with the feed-forward, ungated or gated,
    against 68.9 s without it.
  - But its laps touch the wall: 167-260 contact ticks per run under the law,
    151-160 ungated, and 0, 121 and 0 in base. At 25-sample bins the contacts
    are at 1500-1525, 1825-1875 and 5325.
  - Traced (no perturbation, lap 3, the race's own `LAT` and steering lines):
    both laws leave the corridor's right edge on the bend at 4840-4915, the
    law at most 24.9 units right of the line, base 24.2, against an edge at
    14.7. Both are on the ground and at full lock with the feed-forward
    saturated, so the command is the same.
  - At tick 9604 the fork re-commit (`RaceSim::recommit`,
    `Ai_ChooseBranch`'s state 2, [the branch choice page](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md))
    moves the law's driver from ring sample 4915 to a sibling's sample 1450.
    There the craft is 22.5 units left of that line, outside its corridor's
    -15.1, and 23 units below it. Base, 0.7 units less wide, scores its own
    line better and is not moved.
  - From then on the driver aims at a deck it is not on. The contacts at
    1495-1525 and 1825-1875 are the craft held against the wall steering for
    that line. It is pinned at 31.8 units off from about sample 1880 until it
    is put back at 5334.
  - The re-commit's score then read along the tangent, no height, so a deck
    stacked above or below scored as if under the craft. That was a misreading:
    the original scores height (2026-12-11, below).
  - Two readings of `AiTrack_LocateOnSiblingPath` were tried, one candidate
    per sibling instead of the best-scoring sample:
    - The sibling sample nearest the driver's own located point (the
      reading of [the collision cage page](../ghidra/functions/psp-pulse-usa/collision-cage.md)'s
      step 2) removes every subway contact: lap 68.43 s at three
      perturbations, 0 contact ticks. But it fails both re-commit tests,
      `ai_fork_split_ground_truth::a_craft_shoved_onto_the_other_side_of_a_fork_follows_that_side`
      and `zone_ground_truth::a_zone_craft_that_falls_short_of_05_tracks_first_jump_follows_the_deck_it_lands_on`.
      When the driver's index is still on the route it was shoved off, its
      located point is 89 units from the craft.
    - The sibling sample nearest the craft keeps both tests green but makes
      the same jump on subway.
  - Neither is wired. `0x0887d4d4` was read on 2026-12-11. The search starts from
    the craft's lap-progress cursor's control point (`craft+0xad8`, located from
    the body and honouring the excluded path). It returns the 3D-nearest point on
    the sibling, among the three nearest paths
    ([the branch choice page](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#the-sibling-locate-where-the-search-starts-2026-12-11)).
  - Ported alone, anchored at the own-line sample nearest the craft, it takes
    subway to 0 contacts. It regresses park (Omega and 2048), 2048 cathedral and
    altima, and Pulse `05_Track` field: a craft committed to the wrong side is no
    longer moved back, because ours lacks the original's path-level lap cursor
    and state 2's reset off it. Not wired; numbers on the same page. A height
    term in `fit` would be a condition of ours. Open.
  - The whole of state 2 ported against a path-level lap locate (2026-12-11):
    the reset, the sibling locate with its three-nearest gate, and the
    one-in-eight cadence. Subway's contacts go on both titles: Omega lone 260
    to 2, Omega field 1387 to 11, 2048 field 817 to 43. But park doubles (Omega
    lone VENOM 52 to 103 at null 0, field +3 respawns over 3 nulls), and 2048
    cathedral, bridge, arena and square regress.
    - The reset is not park's way out in ours. With the ring excluded, the lap
      cursor stays on the route the craft was re-committed to at the mouth. For
      the original this is inferred from topology (65), not measured.
    - On cathedral, main's windowed sibling search is what frees a craft
      pinned on a fork nose. The original's one-point locate does not.
    - Not wired
      ([the branch choice page](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#tried-2026-12-11-not-wired-the-whole-of-state-2)).
    - Next: a live count of the original's re-commits at fork mouths.
  - **Closed 2026-12-11** with the height law, the own record and one sibling
    point ([the score is height](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#the-score-is-height-not-distance-along-2026-12-11)).
    VENOM, seeds 1-4, whole races, wall-contact ticks before and after: Omega
    subway lone Elite 260, 0, 580, 235 to 0 each; field Elite 708-833 to 20-32;
    field Novice 3652-5877 to 250-352. Omega park field Elite 170, 34, 170, 112
    to 30, 27, 28, 5. 2048 bridge unchanged; 2048 cathedral field Elite moves
    both ways (8 seeds: 8607 to 9353 ticks, Stalled respawns 3 to 4), each
    respawn the same fork-nose pin after a re-commit both laws make.
- **2048 arena FLASH**, +1.1 % under the gap condition alone at four
  perturbations, is unmoved at six. The 0.5 s a lap it still gives sits mostly
  in bins 200-250, where the two plans' targets differ.
- **Pulse `21_Track` reversed, field VENOM, +1.5 %: weapon hits.** Lone, the
  same circuit is unmoved (+0.4 %) and touches no wall under any law.
  - In the field, the law's runs touch the wall more: 330 contact ticks over 42
    craft-runs, against 134 in base and 158 with the feed-forward ungated.
  - At 25-sample bins, the seven crafts lose 4.0 s a lap between them. Of that,
    0.9 s is in 375-475 with no contact, and the contacts are in 2850; the
    reference plan's targets are unlimited in both stretches.
  - Trace of perturbation -1e-4, samples 2780-2900: no sample there is
    unsupported and no craft leaves the ground, so the law steers exactly as
    the ungated feed-forward does.
  - Slot 6 is hit at 2800 on lap 3 (slowdown timer 1.23 s, 123 down to 33
    u/s) and touches the wall at 2857-2864 while slowed. Base has no hit in
    that window.
- **2048 bridge, Novice lone VENOM, +2.0 %: bimodal.** Its runs come in at
  about 103.5 or about 106.5 s: base slow in 0 of 6, ungated 2 of 6, the law 4
  of 6. In a slow run (no perturbation) the law's best lap is 101.9 s against
  base's 103.1, so the slow mean is one slower lap. Not located further.
- **2048 cathedral, Novice lone VENOM, +19.0 %: the VENOM hull's adapted
  plan fails, and the race falls back to the reference.** Its runs come in at
  80-84 or 103-107 s: base slow in 0 of 6, ungated 1 of 6, the law 4 of 6.
  - In a slow run, the craft is held to 59-61 u/s over samples 3240-3400,
    where base's plan asks 114-122. It brakes on a straight it otherwise takes
    at full throttle.
  - That is not a ceiling. The reference plan is learned on slot 0's hull, and
    its targets there are unlimited. The craft follows it at
    `SpeedPlan::share_for`, the ratio of the two hulls' yaw ceilings (0.578),
    times the Novice's pace share (0.88) of the plan's pace (120):
    120 × 0.88 × 0.578 = 61.
  - It follows the reference because `SpeedPlan::adapt` on the VENOM hull
    (turn 1.040) does not verify: 12 wall ticks at ring samples 1100-1104
    remain after its two passes. Base's adapts clean.
  - The fallback's shares (1 down to 0.85) all verify the same: lap 3,515
    ticks, 59 wall ticks. Share times an unlimited target is still unlimited,
    so the reference is kept at its yaw ratio.
  - **The learning failure.** On adapt's second lap, both laws take the
    left-hander at 941-1030 at 129 u/s, at full lock (wanted -1.8, actual
    -0.83), and run 25-27 units right of the line against a corridor edge at
    8.8. The steering is saturated in both, the feed-forward changes nothing.
    - Base's first lap of the same adapt touched the wall inside the bend
      (1031-1065), lowered there, and leaves the bend at 75-79 u/s.
    - The law's first lap first touched it at 1099, after the bend. Its plan
      stays fast through 1040-1060 (86-93 u/s). It swings from 13 units right
      to 11.5 left across the right-hander at 1061, against a corridor of ±4.
    - The learner lowers at the contact (`Lowering::Window`) and resumes 8
      samples before the earliest changed target. So it restarts at 1096 with
      the craft already 11 units left, at 9 u/s, and touches the wall at any
      ceiling. 14 tries take 1104 and then 1100 to the 16 u/s floor, and both
      are noted unresolved.
  - `Cause::LeftTheRoad` would lower back to where the craft left the road,
    but it applies only to a craft airborne or over a road beneath. A
    grounded slide out of the corridor has no cause of its own.
  - Not wired: a new cause would be a new condition, not a law read from the
    data. Open.
**Shield** over the same runs, sol excepted (the sweep's two labelled columns:
pool lost per completed lap, and the pool when the run stops; base, then law):

| title, level | per lap, base | per lap, law | end of run, base | end of run, law |
|---|---|---|---|---|
| Pulse Elite | 7.51 | 6.59 | 80.8 | 83.4 |
| Pulse Novice | 3.54 | 2.15 | 132.8 | 137.2 |
| Pure, Pure handling, Elite | 7.42 | 7.23 | 78.5 | 78.4 |
| Pure, Pulse handling, Elite | 6.07 | 6.24 | 86.5 | 85.5 |
| HD Elite | 3.50 | 3.50 | 89.0 | 89.1 |
| 2048 Elite | 4.85 | 4.96 | 131.9 | 131.6 |
| Omega Elite | 5.55 | 6.32 | 85.0 | 85.2 |

At Novice every title loses less per lap under the law (Pulse 3.54 to 2.15,
HD 1.77 to 0.99, 2048 2.24 to 1.42).

**Respawns.** Total respawns over the same runs (base, ungated, law), sol
excepted:

| title, level | base | ungated | law |
|---|---|---|---|
| Pulse Elite | 22 | 26 | 11 |
| Pulse Novice | 6 | 3 | 0 |
| Pure, Pure handling, Elite | 30 | 21 | 18 |
| HD Elite | 25 | 36 | 45 |
| HD Novice | 12 | 16 | 14 |
| 2048 Elite | 30 | 15 | 21 |
| 2048 Novice | 20 | 12 | 9 |

HD Elite's rise comes from the feed-forward, not this law: lone FLASH on
`04_Track` takes one put-back per run both ungated and under the law (0 in
base), and the field's rise is on `04_Track`, `12_Track` reversed and
`24_Track` reversed. Its laps are not slower. Not traced further.

**Also seen, not caused by the law.**
- `05_Track` PHANTOM, seed 1, the measured field: slot 4 is put back by the
  cage at sample 96 thirteen times and eliminated.
- The cage loop at 96 is older than the law: without the feed-forward, seeds 2
  and 4 put a craft back there four times each.

## Branch choice at a fork

**Recovered 2026-10-05**, `Ai_ChooseBranch` (`0x08854920`), evidence on
[ai-branch-choice.md](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md):
every opponent flips a fair coin at every fork it reaches, independently, on
entering the path before the fork, and drives the chosen side until it is past
the merge. The excluded path is what its lookahead and its lap progress walk
honour, so a craft on either side reads progress on one scale. Nothing else -
position, class, difficulty, pilot, corridor - enters the choice in Pulse. A
craft knocked onto the other side off the track takes that side instead.

**That re-commit is routine, measured 2026-12-11** on a Pulse `05_Track` field
(VENOM, Novice, weapons on; five captures of the original on two boots). The
original re-commits on 0.61 of fork passages (161 of 262) and ours on 0.45
(48 of 106). Both mostly move a craft the coin sent to the primary side onto
the alternate: 94 % of those passages in the original, 86 % in ours.
- The original does it about 50 control points into the branch, at
  touchdown on the alternate's deck.
- Ours landed at the same place but did it about 1.5 s (about 125 units)
  later, because its score read the record's `+0x20` axis as the tangent. It is
  `down`: the original scores the craft's height off the road, so a craft on a
  deck under its committed side is off the track. **Wired 2026-12-11**: ours
  now re-commits 1 tick after touchdown (median), at x -650 to -689 against the
  original's -658, 0.54 per craft per lap at Novice
  ([the score is height](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#the-score-is-height-not-distance-along-2026-12-11)).

So on that circuit, re-commits at the mouth are not where ours parts from the
original. Evidence and tables:
[ai-branch-choice.md](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#re-commits-on-05_track-measured-2026-12-11).

2048 (`0x8119ae90`), HD (`FUN_000fe818`) and Omega (`FUN_012c0480`) flip the
same coin. 2048 adds an authored per-circuit override after it (circuit record
`+0x150`/`+0x154`/`+0x158`, source not found) and a different re-commit; neither
is ported. See [the 2048 page](../ghidra/functions/vita-2048-eu-v104/ai-branch-choice.md).

**Ported 2026-10-05**, for every title, since all four flip the same coin:

- **The coin** is `oag_ai::branch::coin`: bit 8 of a draw off `oag_core::Rng`
  seeded from the driver's own seed and a per-driver visit counter, so it moves
  no other roll in the race (49.6 % alternates on the first draw over 14,000
  seeded craft, 50.0 % after). The draw source is ours; the fairness, the timing
  (on entering the pre-fork path) and the hold to the merge are the original's.
- **The geometry** is `oag_race::course::Route`: every way from a ring fork back
  to the ring, including 2048's multi-path alternates and forks nested inside an
  alternate (`square`, `mall`, `subway`), which `Course::branches` - the
  Repulser's narrower view - drops. A nested route is picked by rolling its
  coins in order (`oag_ai::branch::choose`), so two forks deep is one in four.
- **The line** is ours: one AI line per route, the ring from the route's merge
  round to its split and then the route's own samples, built by the same
  `racing_line` the ring's is (`oag_raceplay`'s `routes` module). A driver's
  index is into whichever line it is on, and every consumer that pairs it with
  a line, a sample or a plan asks `RaceSim::line_of` / `ai_sample_for` / `plan_of`.
- **Chosen, not measured**, each forced by a measured failure on `05_Track` or
  `07_Track` (`cargo run -p oag-game --example fork_trace`):
  - the driver holds its draw (`Branching::pending`) and moves onto the route's
    line only 320 samples short of the split, so the shared stretch is driven
    on the ring's line and plan;
  - each route has its own speed plan, and **a route whose plan does not lap
    clean and contact-free is not offered to our driver's coin** (its share
    stays on the ring): `07_Track`'s route parks our craft under the ring's
    bridge without a wall touch, so our driver never takes 07's route ([where
    each undriven route
    fails](#where-each-undriven-route-fails-its-verification-2026-10-31)).
    The original's driver is offered it
    ([below](#who-is-offered-which-route-2026-12-25));
  - across the stretch where a route is still within 8 units of the ring, its
    corridor is held to 1 unit either side of its line: a Novice on the far
    side of path 1's corridor rode the ring's take-off ramp and met the divider
    every lap;
  - the re-commit (below) never fires in the air and needs a margin of 1, two
    guards of ours with what each stands in for
    ([the re-commit's guards](#the-re-commits-guards-2026-12-11)). Its own record
    is the committed line's sample nearest the craft within the driver's search
    window, our analog of the lap cursor.
- **The re-commit** is otherwise the original's Pulse rule: on the craft's
  round-robin tick (one in eight, `racer+0x360`), off the track and moving, a
  craft scored better on a sibling (`|across| * 10 + height`, at the sibling's
  sample nearest the craft's own record) switches to it.
- **Lap progress** on a route is read off the ring span it replaces - see
  [lap counting](lap-counting.md#where-we-differ).

### Who is offered which route (2026-12-25)

`Ai_ChooseBranch` checks nothing before it flips. So **the original's driver is
offered every authored route**, and **this project's driver only those its speed
plan drives clean** (chosen, not measured; it paces a road by the plan). What each
craft's coin offers (`RaceSim::step_branching`):

| Craft | Routes offered |
| --- | --- |
| Opponent in the original's field | all |
| Opponent on this project's driver | those with a verified plan |
| Such an opponent during an Autopilot stint | those with a verified plan: our driver has the craft back when the stint ends |
| Player's craft on the original's autopilot | all |
| Player's craft on this project's autopilot | those with a verified plan |
| A mod's `prefer-route` | the same list as the coin of the driver that flies |

A race that only the original's driver flies therefore learns no speed plan,
on a circuit with forks either. Pinned by
`original_ai_ground_truth::the_original_field_learns_no_speed_plan_on_a_fork_either`
and `original_ai_ground_truth::the_originals_coin_sends_craft_down_outpost_7s_lower_road`.

**Which circuits this moves.** Every fork route of every title, four classes,
seed 1 (`stuck_census::fork_plan_census`). All verify, so nothing was held back,
except: Pulse `07_Track` and `23_Track` (07 reversed) at every class on both discs;
2048 `bridge` at PHANTOM; 2048 `sol` at FLASH, RAPIER and PHANTOM; Omega `sol` at
RAPIER and PHANTOM. Over 84 races of the original's field on the forked circuits
(Elite, VENOM and PHANTOM, seed 1, weapons off), offering every route alone leaves the race hash
equal wherever every route verifies. With weapons on it can differ there too, because the
[Turbo gate](#the-turbo-gate-reads-the-plan) no longer sees a plan.

**Outpost 7's lower road is authored to be driven beside its line.** The ring bridge's
structure stands on the line's middle. The points there author the
[lane band](../ghidra/functions/psp-pulse-usa/ai-controls.md) that keeps the original's lane
target out of it, on this road alone of the whole disc
([track.md](../formats/track.md), "Lane band"). `RaceSim::original_tick` read the band and the
speed floor at the driver's index in the ring's table, also for a craft on a route, so no craft
saw it. Read on the craft's own line (`sample_index_for`), the road is no harder than the ring.
Pulse PSP, `07_Track` and `23_Track`, 8 seeds, four classes, Novice and Elite, with and without
the player's craft on autopilot, weapons on, 1,920 craft a column:

| | Lower road held back | Offered, ring's band | Offered, own band |
| --- | --- | --- | --- |
| Never finished within 30,000 ticks | 0 | 76 | 0 |
| Held in one place for over 6 s | 0 | 182 | 0 |
| Destroyed | 55 | 74 | 67 |
| Wall ticks per lap | 11.9 | 64.8 | 7.7 |
| Put-backs per lap | 0.0049 | 0.0532 | 0.0041 |
| Mean finish | 142.0 s | 148.2 s | 143.0 s |

The held craft stood at line index 2420 and 2480 on 07 (2400 and 2460 on 23), where our driver's
verification [parks](#where-each-undriven-route-fails-its-verification-2026-10-31): one read 113
units per second without moving and without a hull contact, held by `wall::pre_integration_clip`,
which neither the stall rescue nor the [pinned rule](#a-craft-pinned-in-one-place-2026-12-25)
sees. Pinned by
`stuck_census::outpost_7s_lower_road_steers_the_originals_field_clear_of_the_bridge`.

**The original reads both from the road the craft is on** (static, PSP USA, confidence 85). The
lane planner takes the band from the point at `craft+0xae4`
([ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md)), and the speed floor is read
through the racer's `+0x254`, which is the same word (`racer+0x248` is `craft+0xad8`). That word is
the point pointer of the cursor `Craft_UpdateLapProgress` (`0x08842a18`) locates from the body's
position, honouring the path the coin excluded
([ai-branch-choice.md](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md)), so it is a point of
the committed road. That the band means "keep clear" has no live capture.

The same read moves the original's field on three more forked circuits, whose routes author their
own values: Pure's Sinucit and HD's `05_Track` and `13_Track`. It moves none on 2048 or Omega.

On `bridge` and on both `sol`s the newly offered
routes cost nothing measurable: no craft failed to finish, before or after.

Which routes are driven by this project's driver (Ace, VENOM, 2026-10-05): Pulse 05 and 14 yes, 07 no;
Omega's copy of `altima` both.
2048: every route on `square`, `park`, `tower`, `mall`, `bridge`, `arena`,
`subway` and `altima`; none on `cathedral` (both fail only their standing start,
[below](#where-each-undriven-route-fails-its-verification-2026-10-31)) or `sol`
(no route laps, and the ring's own plan does not verify there either; measured while `sol` loaded no floor, its routes not re-measured since: [`sol`](#floors-in-the-speed-plan-2026-10-11)).
Re-measured 2026-10-31 at Elite over four classes and seeds 1-3 (`route_plan_board`):
the same except `square`, whose ring plan verifies at no class and whose routes 1-3
verify only at RAPIER and in two of three PHANTOM seeds; Pulse's reversed
`07_Track` forks too and its route never verifies.

Measured on the result: a full field on `05_Track` over a race decided 17 times
for the ring and 24 for the route; on 2048's `altima` over three laps, 13/7 at
one fork and 6/16 at the other, every running craft within a lap of the rest
(`ai_fork_split_ground_truth.rs`). `race_ground_truth`'s lone-craft board stays
all twelve clean with no respawns, best laps as before except 05 (34.8 ->
34.6 s). de Konstruct Black's destroyed-craft board moved 5 -> 6 forward, no
loss on the route (`ai_dekonstruct_black_ground_truth.rs`).

**Not ported**: 2048's per-circuit override (circuit record `+0x150`), its
per-craft construction coin and its own re-commit; pad-seeking while on a route
(the pads sit on ring indices).

#### Put back on a fork route

An opponent our own rescues put back (`Beneath`, `Stalled`) while it is on a fork route goes to
the sample its driver stood on, on that road, and keeps the route and its index
(`Race::respawn_on_its_line`). The place used to be looked up in the ring's table with the
route's index: 864 units away in the case the test below holds still. The original's own triggers
place a craft by its crumbs and are not affected.

Where the road authors a lane band over the racing line, the craft goes to the band's edge nearer
to it. **Chosen, not measured**: the original has no such rescue. Without it a craft on `23_Track`
(VENOM Novice, seed 2) was put back against the bridge structure 20 times, until it was wrecked.

Same 1,920 craft as above:

| | Ring's table | Own road | Own road, beside the band |
| --- | --- | --- | --- |
| Held in one place for over 6 s | 0 | 4 | 0 |
| Destroyed | 67 | 70 | 68 |
| Wall ticks per lap | 7.7 | 8.6 | 7.9 |
| Put-backs per lap | 0.0041 | 0.0083 | 0.0042 |

Eight of those 256 races move. Over every circuit of every title with both drivers (Novice, VENOM
and PHANTOM, two seeds, 1,376 races) five move, all on forked circuits: `23_Track` (the original's
driver), and with our driver 2048 `cathedral` (one), Omega `cathedral` (two) and Omega `subway`
(one). At Elite, seed 1, one of 84 forked races moves: Omega `subway` VENOM, 1,266 to 1,191 wall
ticks.

Pinned by `stuck_census::a_craft_stalled_on_a_fork_route_is_put_back_on_it` and
`stuck_census::a_craft_stalled_at_outpost_7s_bridge_is_put_back_beside_it`.

### The re-commit's guards (2026-12-11)

The original's state 2 (`0x08854920`-`0x08854e5c`, read instruction by instruction from
the PSP USA `BOOT.BIN`) has **no margin** (`0x08854e00 c.le.s f20,f12`, the own score
`|across| * 10 + height` with nothing added), **no airborne test** (no grounded flag is
loaded) and **no mouth test** (nothing compares the sibling point with the own point).
Its only gate ahead of the states is the round-robin byte `racer+0x360`
(`0x08854930`), so it runs one tick in eight per racer, phased by the racer's index
([the round robin](../ghidra/functions/psp-pulse-usa/ai-controls.md#the-round-robin-0x360-tick)).
2048's gates on its turn flag `racer+0x988` (`0x8119ae9e`), which 2048 sets every tick
([2048's AI](../ghidra/functions/vita-2048-eu-v104/ai-controls.md)), so there it runs
every tick. Ours follows the title's driver laws (`every_tick`,
`round_robin_pre_increment`): Pulse one in eight, HD and Omega one in eight a tick
later, 2048 every tick. Omega: inherited from its measured `every_tick` (false); the gate
in Omega's `FUN_012c0480` is not read.
Ours ran every tick with three guards of its own, and scored the craft's own side at
its nearest spline sample and each sibling at a sample too. Each guard was taken out
alone and measured (`recommit_board`, VENOM, release; walls summed over the field;
shield is the field mean, per-lap at each lap's end and end-of-run), first under that
sample score, then under the original's own scoring (the projected lap-cursor record
against the sibling's control point,
[read here](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#the-re-commit-scores-a-projected-record-against-a-control-point-2026-12-11)).
Result: the original's scoring and its turn gate are wired; the margin, the airborne
guard and the mouth rule stay as ours, each standing in for a named cause.

**Each guard removed alone, sample score.** Pulse `05_Track` with the original's driver at level 0
(the measured capture's setup), Novice, seeds 1-4; 2048 `cathedral`, our driver, field
Elite, 16 seeds; Omega `park`, our driver, field Elite, seeds 1-4. Omega `subway` is
identical in every row.

| Variant | 05 re-commits per craft-lap | 05 in the air / pre-merge | 05 walls | cathedral walls (resp) | park walls (per-lap / end shield) |
| --- | --- | --- | --- | --- | --- |
| all three guards, every tick (before) | 0.54 | 0 / 0 | 117 | 13,337 (4) | 90 (51.5 / 36.0) |
| margin off | 0.54 | 0 / 0 | 117 | 8,743 (5) | 707 (61.4 / 41.0) |
| airborne guard off | 0.52 | 40 / 0 | 60 | 13,337 (4) | 90 (51.5 / 36.0) |
| mouth rule off | 0.58 | 0 / 4 | 136 | 16,886 (2) | 80 (57.0 / 37.7) |
| all three off | 0.87 | 73 / 3 | 40 | 15,539 (0; 13,410 flips) | 131 (65.7 / 45.5) |
| all three off, one tick in eight | 0.89 | 72 / 3 | 41 | 27,544 (0; 3,174 flips) | 96 (56.0 / 45.9) |
| margin and airborne guard, the title's turn gate | 0.57 | 0 / 3 | 61 | 16,886 (2) | 78 (52.2 / 37.4) |

**Under the original's scoring and turn gate.** The same rows; cathedral at 8 seeds
(the sample-score start is 9,353 there), with 16 seeds where it decides.

| Guards left | 05 re-commits per craft-lap | 05 in the air / pre-merge | 05 walls | cathedral walls, 8 seeds (flips) | park walls (per-lap / end shield) |
| --- | --- | --- | --- | --- | --- |
| **margin, airborne, mouth: wired** | **0.54** | **0 / 0** | **60** | **6,531 (4); 16 seeds 9,092** | **78 (52.2 / 37.4)** |
| airborne, mouth (margin off) | 0.54 | 0 / 0 | 60 | 7,706 (12) | 213 (61.7 / 49.6) |
| margin, airborne (mouth off) | 0.57 | 0 / 3 | 61 | 8,909 (5); 16 seeds 11,472 | 78 (52.2 / 37.4) |
| airborne only (margin and mouth off) | 0.57 | 0 / 3 | 61 | 15,899 (22,058) | 248 (58.4 / 41.2) |
| none | 0.88 | 71 / 3 | 34 | 15,970 (22,024) | 81 (58.9 / 55.3) |

On `05_Track` the scoring alone moves nothing (the mouth-off 05 rows are the sample
score's mouth-off row to the digit); on cathedral it takes the three-guard set from
13,337 to 9,092 walls over 16 seeds.

The original on `05_Track`: 0.61 per passage, 9 pre-merge re-commits in 262 passages,
every re-commit onto the deck at 1-5 above it with the deck scoring 0.2-3.1
([the capture](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#re-commits-on-05_track-measured-2026-12-11)).
05 per-lap / end shield, Novice: 130.6 / 128.9 before, 130.8 / 129.3 wired. Elite (the
original's driver): rate 0.57 both, walls 132 -> 160, respawns 7 -> 6, end shield 71.8
-> 75.4 with the mouth rule off; wired (rule kept), Elite 0.51, walls 166, respawns 5,
per-lap / end 79.6 / 71.8. Cathedral, before -> wired: 8 seeds walls 9,353 -> 6,531,
per-lap / end shield 109.7 / 114.6 -> 113.7 / 123.6; 16 seeds walls 13,337 -> 9,092,
per-lap / end shield 105.9 / 109.8 -> 109.1 / 113.5. Park, before -> wired: walls 90 ->
78, per-lap / end 51.5 / 36.0 -> 52.2 / 37.4.

- **The mouth rule is our driver's only (2026-12-25).** The original's driver goes without it, in its
  Autopilot and in its own field. On Outpost 7 reversed (`23_Track`) the lower road runs 26 units
  under the ring, within a track width, so with the rule a craft that missed the bridge's ramp and
  landed below kept steering at the bridge above it: up to 2,783 ticks against the pillars in
  seeds 1-4 at VENOM Novice, and one craft of the census never finished. Without it the craft
  takes the lower road and drives on
  (`stuck_census::a_craft_under_outpost_7s_bridge_takes_the_lower_road`), and
  `a_craft_short_of_05_tracks_merge_is_re_committed_as_the_original_does` is a gate. What follows
  is why our driver keeps it.
- **The mouth rule stays, ours, for 2048 `sol`.** It hides the original's pre-merge
  re-commits on `05_Track`: without it ours re-commits ring to route at x -721 to -704,
  z 180-213, inside the original's spot, 3 in 84 craft-laps against the original's 9 in
  262 passages, and the original's driver's rate rises 0.54 -> 0.57 toward its 0.61
  (`a_craft_short_of_05_tracks_merge_is_re_committed_as_the_original_does`). But on 2048 `sol` at Skilled, without it the
  re-commit moves other craft onto route 1 at ring sample 5185, where they drive its road
  (ring 20, route 1.5), and in that race slot 6 falls into the reset zone in the gap after
  the descent's speed pad (line index 3272) every 293 ticks, 20 times, and never laps
  (`sol_ground_truth::a_field_of_seven_laps_2048_sol_at_skilled`). It stands in for
  route 1 and the gap being undrivable by our craft.

  Slot 6 makes no re-commit in either run, so the rule reaches it only through the race.
  The gap is ours in both: with the rule, slot 6 also falls into that reset zone (line
  index 3274, tick 6135), gets through on the next approach and laps, and is reset there
  twice more on lap 3. Without it, the first fall comes at tick 6177, and every reset puts
  slot 6 back to repeat the same 293-tick approach, which fails 20 times. A reset there is a
  loop our driver cannot break by itself, and the rule's effect is which state the field
  is in when slot 6 meets it. The first divergence between the two runs is slot 7's
  re-commit onto route 1 at tick 1600, which the rule skips; from there the other craft's
  positions, contacts and weapon fire differ. So the rule is not a guard for the gap. It
  keeps the field in a race where slot 6 escapes, and the real cause is the gap: a craft
  put back before it cannot clear it. On cathedral it also takes 2,448
  wall ticks off the fork-nose pin (16 seeds, nose 5,581 -> 3,133; elsewhere 5,877 ->
  5,947).
- **The airborne guard stays, ours.** Without it ours re-commits over 05's deck at
  45-50 high (the deck is at 26-43), scoring the deck 6.3-18.6 (median 11); under the
  original's scoring the deck scores 1.8-21.6 (median 11) at 71 in-air re-commits, still
  not the original's 0.2-3.1. The original never re-committed there, though its state 2
  has no airborne test, so something outside state 2 holds it back. Neither the round
  robin nor the projected record is it. Not found; whether `Craft_UpdateLapProgress`
  moves the lap cursor (`racer+0x260`) while a craft is in the air is the first thing to
  read. Pinned by the touchdown test
  (`a_craft_landing_on_the_other_side_of_05_tracks_fork_follows_it_at_touchdown`).
- **The margin stays, ours, for two causes in our driver.** Under the original's scoring,
  margin off: park's walls go 78 -> 213-248. At park's fork mouth (x about 800) our
  craft runs just over the ring's edge, so the ring's record scores it 1.08-1.23 (the
  on-track test passes only inside the width) and route 3's control point 0.91-1.11; the
  strict `<` moves it onto route 3 while it drives the ring. With the mouth rule also off,
  a craft pinned on cathedral's fork nose (x 3946, z -5) is moved between the sides every
  tick (22,058 times over 8 seeds). So the margin stands in for our driver's line at
  park's mouth and our steering into cathedral's nose; with the original's scoring, our
  discrete record is no longer among the causes. Pinned by
  `a_near_tie_at_omega_parks_fork_mouth_keeps_the_ring`.
- **The round robin** is the original's. Every re-commit of a field falls on one residue
  of `tick - slot` modulo eight (the touchdown test). The original's own field reads its
  counter; with our driver the phase is `tick % 8`. Cost, our driver on `05_Track`, 8
  seeds, wired set: Elite respawns 4 -> 5, Novice 1 -> 1 (mouth rule off: 4 -> 7). Traced,
  the extra respawns are all one failure of ours that the round robin does not cause: a
  craft leaves the ring's crest at x -545 rising at about 77 units/s, flies at y 60-63 for
  about a second, stops dead at x -649 (ring index 207), falls onto route 1's deck and
  crawls there until the cage rescue fires (put back at x -418 to -445, z -527). Every
  tick, the same run meets it too (seed 2, slot 1, tick 3008). The round robin only moves
  a deck re-commit a few ticks, which changes which craft reach that crest.

**Where the field's shield went when the height score landed.** The height law
(`fork_placement_score`) lowered the field's end-of-run shield on Omega `park` (47.4 ->
36.0) and Pulse `05_Track` (77.4 -> 71.3), our driver, field Elite, seeds 1-4, while
wall contact fell. Split per craft by source (walls charged; pair contact lost; weapons
lost, the pool's fall across every weapon phase), tangent law -> height law:

| Row | Walls | Craft contact | Weapons | Per-lap shield, laps 1-3 | End shield |
| --- | --- | --- | --- | --- | --- |
| park | 3.5 -> 0.8 | 6.7 -> 10.8 | 71.6 -> 81.3 | 54.7 / 68.2 / 60.4 -> 57.6 / 47.5 / 49.6 | 47.4 -> 36.0 |
| 05 | 3.2 -> 1.3 | 5.7 -> 7.8 | 24.4 -> 25.7 | 84.9 / 80.8 / 78.1 -> 85.6 / 78.9 / 77.0 | 77.4 -> 71.3 |

Weapons and craft contact rose; walls fell. On 05, seeds 1 and 4 are bit-identical and
the whole drop is seed 3's race (weapons 14.7 -> 26.0, contact 2.9 -> 5.8). Inferred,
not traced: craft that used to lose ground on the walls now stay in the pack and meet
more of its weapons and bumps. Omega's pool is refilled during a race, so there the
losses exceed the pool's fall.

**A fork inside another fork's stretch (2026-12-29).** A craft on the ring is scored against
the routes of one fork: of the forks whose stretch, split to merge, holds it, **the one that
split last** (`fork_behind`). The original's sibling is topological: the entry junction's other
successor
([the sibling locate](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#the-sibling-locate-where-the-search-starts-2026-12-11)),
so past the inner fork's junction it is the inner fork's road there too. Ours took the first fork
in ring order. On a track file whose second fork leaves inside the first one's stretch, that is
the outer fork: a craft that had drawn the ring, was slowed at the inner split and drifted onto
the inner road was never offered it, steered for the ring through the wall between them, and was
put back as stalled.

- Forks with the same split are routes of one fork, so a tie names the same fork.
- Measured on that track file, eight craft on our driver, 5 laps, weapons on, 100 seeds a class,
  put-backs before -> after: VENOM 0 -> 0, FLASH 1 -> 0, RAPIER 1 -> 0, PHANTOM 3 -> 0.
- A craft committed to the outer fork's route is still scored against that fork's roads only. In
  the same 400 races no craft held the outer route while on the inner one, so that arm is unchanged.

Test: `tests::put_back_road::a_craft_knocked_onto_the_inner_of_two_forks_follows_it`.

**No disc circuit moves.** Over every circuit of Pulse (PSP and PS2), Pure, HD Fury, 2048 and
Omega, Pulse's and Pure's DLC packs included, the only one whose forks overlap is `mall` (2048
and Omega: the fork at ring index 4740 runs over the start line to 2184, and the one at 112 lies
in it). Ring order already names the later split there, because the outer stretch wraps. The fork
chosen is the same at every ring sample of every circuit. Race hashes, before and after, are
bit-identical in all 1,008 races compared: every circuit on the six discs (both drivers, VENOM
and PHANTOM, Elite, seed 1) and `mall` on both titles (both drivers, four classes, Novice and
Elite, with and without the player's craft, seeds 1-5).

### A craft put down on a route (2026-12-27)

A put-back or a jump tells the driver where the craft now is (`RaceSim::reseat`). It read the
ring's nearest sample alone, so a craft put back on the other arm of a fork, or on a deck over
or under the ring, was told it was on the ring and steered for that road, some of the time back
down the lap.

`RaceSim::route_under` now names the route when a route's road holds the position and the
ring's does not. A road holds a position when it is within that sample's width, within 16 units
of its surface and within 12 units along it (both chosen; the test is the re-commit's placement
test). The craft is then seated on the route's line as `seat_on_route` seats it. Everything
else, shared mouths included, is read as before: the ring's nearest sample. The route is taken
whether or not it has a verified speed plan, since the craft is already on it.

Callers: both put-backs (the `Reset` state and our rescues), `move_to` (jumps) and a craft that
[lands on another road](lap-counting.md#a-craft-that-lands-on-another-road), for our
driver and the original's alike, since both fly `line_of`. A network correction does not come
through here: it adopts the server's whole driver state, route included.

Measured 2026-12-27, Venom, slot 0 put back with a 200 units/s latch at every tenth sample of
each arm that is 30 units or more from the ring, then watched for 300 ticks. "Against" counts
ticks moving against the spline's nearest tangent. Before and after:

| Circuit | Places | Against | Wall | Further put-backs |
| --- | ---: | --- | --- | --- |
| 2048 `mall` | 629 | 99 to 27 | 553 to 4 | 34 to 0 |
| HD Anulpha Pass | 82 | 63 to 50 | 4 to 3 | 0 to 0 |
| Pulse `05_Track` | 64 | 0 to 0 | 14 to 0 | 3 to 0 |
| Pulse `07_Track` | 42 | 0 to 0 | 1546 to 1322 | 1 to 0 |
| Pulse `14_Track` | 42 | 0 to 0 | 62 to 0 | 0 to 0 |

```sh
OAG_SWEEP=1 cargo nextest run -p oag-raceplay -E 'test(put_back_road_sweep)' --run-ignored all --no-capture
```

"Before" is the same command with `reseat` reading the ring alone. `07_Track`'s arm has no
verified plan, so our driver flies it on the corner model and still touches its walls.

The fault is much larger on a circuit whose roads run over each other. On a track file of ours
with four forks on two levels (not in this repository, so not reproducible from it), Phantom,
229 places on the arms: 14453 ticks against to 0, 19669 wall ticks to 0, 13 further put-backs
to 0, and 124 ring places at 0 against and no wall contact both before and after.

Pinned by `tests::put_back_road` (Pulse `05_Track`, `07_Track`, `14_Track`, HD Anulpha Pass,
2048 `mall` and a forked copy of our own oval). On the disc circuits the test turns on the seat:
at its three places per arm the craft did not drive backwards without the fix either. 2048 is
checked here; Omega runs the same code on the same circuit layouts and was not run.

### A route's plan learned on its driven stretch only: built, measured, not adopted (2026-10-31)

**Today's law stands**: a route's plan is learned over a whole lap of its line
(the ring from the merge round to the split, then the route), from the merge at
rest, though a craft only follows it from the switch (`SWITCH_SAMPLES` = 320 short
of the split, or the first sample of the pre-fork path if that is later) to the
merge. What a route plan's `steps` count (`oag_ai::plan::Report::steps`): the brake
calibration, every learning tick including rewound ones, and every verification
tick, for both searches where the whole-window one verified; verification is not
bounded by `ROUTE_PLAN_BUDGET`, which is how Pulse `07_Track` (Outpost 7)'s
unlappable centre ramp spends 131,456 steps at VENOM (65,600 to 131,200 on its
reversed layout, which forks too). Each other hull then adapts each route plan
over the whole lap again.

**What was built** (lane `route-plan-trim`, in its branch history; ours, chosen):
the reference route plan learned only from 120 samples before the switch to 120
past the merge, seeded with the ring plan's ceilings outside it; the craft starting
from the reference's own state on its ring plan's flying lap where it reaches that
point; the ring's line up to the switch and from the merge, the route's line
between (the two lines a racing craft is moved between); braking calibrated on
the route line as before. A circuit with no ring plan (2048 `square`, `sol`) keeps
the whole-lap path.

**Cost** (reference route plans per circuit, all its routes summed, mean over
four classes x seeds 1-3; the stretch column includes the one arrival run the
routes share; release, the `route_plan_board` sweep, Elite, load 1.2-9; Outpost 7's
131,456 is `07_Track` at VENOM alone, the row is the mean over classes):

| circuit | main | stretch | ratio |
| --- | ---: | ---: | ---: |
| Pulse `05_Track` | 17,882 | 8,324 | 0.47 |
| Pulse `07_Track` | 126,487 | 56,240 | 0.44 |
| Pulse `14_Track` | 24,589 | 7,395 | 0.30 |
| 2048 `altima` | 78,292 | 16,114 | 0.21 |
| 2048 `bridge` | 180,705 | 27,576 | 0.15 |
| 2048 `mall` | 160,088 | 38,465 | 0.24 |
| Omega `altima` | 72,212 | 16,134 | 0.22 |

Over the whole board the reference route plans fell from 19.3 M to 8.6 M steps
(0.45x); with the hulls' copies, which stayed whole-lap, 38.5 M to 29.9 M (0.78x).
2048 `cathedral`'s two routes verified at every class (none do today) and a full
field drove them: 390 traversals, wrecked craft 9 to 5 over the twelve races.

**Why it was not adopted**:

- **de Konstruct Black** (`ai_dekonstruct_black_ground_truth`, Pulse `05_Track`
  forward, PHANTOM) destroyed 3, 2 and 3 craft against main's 0, 1 and 1: seed 1
  over its bound of 2. Its bound is fragile: main itself destroys 5, 4, 5 and 5
  (seed 3 hitting 3) under `OAG_PERTURB` of +-1e-5 and +-2e-5, and the stretch
  build 6, 3, 4, 4; 25 against 21 craft over the same 15 runs. A gate that fails
  is still a regression, and a bound may only fall.
- **The route itself drove worse there**: the reference hull on 05's route at
  PHANTOM, alone and forced down it, 594.0 to 607.3 ticks a traversal with 4 to 8
  wall ticks; a full field's wall ticks on it 145 to 308 (seed 1).
- **Per-route solo rows moved both ways** (113 better, 89 worse of 726), inside the
  spread a 1e-5 gravity perturbation of main alone gives (243 better, 276 worse);
  summed, traversal ticks -0.15 % and wall ticks 1,131 to 976. **Field wall ticks
  on the routes rose outside that spread** on 2048 `altima` (main 435, perturbed
  429-442, stretch 625), `arena` (248, 228-255, 430) and Pulse `14_Track` (783,
  736-756, 945); `subway`'s rise (578 to 781) is inside its (490-1,100).
- **2048 `altima` PHANTOM**, a craft forced down route 0 unperturbed fell into a
  rescue-placement loop on the ring near sample 1,550 (34 rescues; the family of
  `sol`'s and the `29_Track` reversed loop above), which main never reached in
  six perturbed runs and the stretch build reached in one of four.

**Three findings that hold whatever the learner**:

- **A route copy for another hull must not be adapted on the stretch alone.**
  Every hull's copy on Pulse `14_Track` PHANTOM verified clean on its stretch
  without lowering anything and then scraped the approach wall at route samples
  2678-2720 in a lone race (0 to 60 and 90 wall ticks at Ace). The whole-lap
  adaptation lowers that approach to 143-156 u/s against 168-188; the learner
  steers without the plan and the race's driver with it, so a stretch-clean copy
  is not race-clean.
- **A synthetic arrival is not enough**: starting the stretch at the ring plan's
  speed on the route's line flipped 2048 `arena`'s routes clean or not with the
  lead-in's length (120 samples: route 2 failed at the switch; 320: route 1 did).
- **The player's autopilot flies the original's driver**, which reads no plan: a
  measurement of the plans has to set `RaceSim::set_autopilot_tuning`, as
  `route_plan_board` now does.

The measuring command (`crates/raceplay/tests/route_plan_board.rs`):

```sh
OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 OAG_ROUTE_BOARD_OUT=board.tsv \
  cargo nextest run --release -p oag-raceplay --run-ignored all \
  --no-capture route_plan_board
```

### Where each undriven route fails its verification (2026-10-31)

Lane `route-coverage`, a measurement: nothing a race does changed. The tool is
`route_verify_probe` in `crates/raceplay/tests/route_plan_board.rs`. It learns a
route's reference plan exactly as the race does (`SimRace::probe_route_plan`: the ring
plans first, for their reference hull, then `SpeedPlan::build_within` on the
route's line) and replays the plan's final verification tick by tick
(`oag_ai::plan::probe::verify`, the same loop as `SpeedPlan::verify`). Each
failure is printed with its line index read as **ring** (the ring from the merge
round to 320 samples short of the split, which a racing craft drives on the
ring's line), **lead-in** (the last 320 ring samples, where a racing craft is
already on the route's line) or **route** (the route's own samples). Options:
`OAG_ROUTE_PROBE_STAGES=<tick>` re-steps one tick stage by stage
(`probe::stages`), `OAG_ROUTE_PROBE_STUCK=<ticks>` counts no progress as a stall,
`OAG_ROUTE_PROBE_FLOOR=a..b` maps the surfaces under the line,
`OAG_ROUTE_PROBE_RING` probes the ring's own plan. `route_original_probe` forces
the route on slot 0 under the autopilot, which flies the ported original driver.
Release, seed 1, Elite unless said, load 1.3-2.1:

```sh
OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 OAG_ROUTE_BOARD_ONLY=pulse/07_Track \
  OAG_ROUTE_BOARD_SEEDS=1 cargo nextest run --release -p oag-raceplay \
  --run-ignored all --no-capture route_verify_probe
```

**The census** (every forked circuit of every title, four classes, seed 1; 168
route plans, 3.5 minutes): 122 verify clean. Of the 46 that do not, 16 fail only
on a lap-1 rescue on the ring stretch (all and only `cathedral`'s two routes, 2048
and Omega, every class), 8 are Pulse `07_Track` both ways, 12 are `sol` (with no floor loaded; 2026-11-03), and 10 are
`square`.

#### `cathedral`'s two routes are offered (2026-10-31, lane `cathedral-route-start`)

`route_clean` (`crates/raceplay/src/speed_plan.rs`) no longer fails a route plan for
a rescue on the verification's standing lap at a line index below `kept - 320`
(`routes::SWITCH_SAMPLES`), the ring stretch before the lead-in. The verification
lists them (`oag_ai::plan::Report::verify_standing_rescues`, read only here); a
flying-lap rescue is still a failure and clears the lap time. **Chosen, not
measured**: the race's own rescue pose at the merge is unmeasured. Census, seed 1,
every forked circuit, four classes (`route_verify_probe`, release, 7 minutes): the
only plans with a clean verification except for standing-lap rescues are the 16
`cathedral` ones (8 on 2048, 8 on Omega, one rescue each, lap-1 index 0-3); the
verdict can change nowhere else, so no other route or ring plan changes a bit.
2048 and Omega: one table, one rule, **ported** (both measured).

#### Pulse `07_Track` (Outpost 7): the route runs into the ring's bridge

The route (spline path 1, 992 samples) is a lower road. Over it the ring (path 0,
the excluded sibling for a craft that drew the route) climbs a `MagFloor` ramp from
route sample 195, crosses a bridge about 26 units up and comes back down at sample
792. The ramp foot and its supports stand **in the middle of the lower road, on the
route's own line**: the authored racing-line offset of path 1 is 0 there and its AI
corridor is about -33 to +27 wide, while the structure is about 18 units wide
(ramp foot offsets -8 to +4 at samples 196-208, wedges -10 to +8 at 252-269 and -14
to +4 at 716-731, the descending ramp's foot -2 to +8 at 784-792; a cast through
the hull's reach every 2 units across the corridor). Beside it the road is clear.

What the forward VENOM verification does, tick by tick:

1. Ticks 2175-2184, route samples 193-201: the craft rides onto the ramp foot at
   121 u/s on full throttle (the plan's target there is 718, nothing limits it),
   climbing 31-37 u/s, and slows to 76 u/s.
2. Tick 2185, sample 201: **the magstrip hold pulls it down through the ramp.** The
   step's `forces::evaluate` moves the body -3.89 in Y and zeroes its climb. The
   hold ran at blend 1 on the route's own track sample (the lower road, flat
   normal), section height 7.85 against a measured 3.88 off the ramp's `MagFloor`
   hit: a mismatch of 3.97, under `HEIGHT_MISMATCH_LIMIT` (5.0), so the section
   wins over the ray (`maglock::Hold::from_sections`). The craft is now under the
   ramp's sheet, inside the structure.
3. Ticks 2186-2246: it drives on the lower road inside the structure to route
   sample 264 (line index 2488).
4. From tick 2246: **parked, at speed.** A `Wall` face 4.65 units ahead of the centre
   (the wedge's back, normal (0.79, 0.61, 0), facing away from the craft) is met by
   `wall::pre_integration_clip`'s ray every tick, which puts the body back 0.9 of
   the overshoot, exactly one tick's travel (2.04 units at 122 u/s), and leaves the
   velocity alone. No hull probe touches the wall, so there is no contact; the
   forward speed reads 112 to 128 u/s, so the stall test (under 4 u/s) never fires;
   and `NEVER_STUCK` turns the progress test off. Nothing fails, and the run sits
   there until the verification's own cap (8 x the line's 3,216 samples = 25,728
   ticks): `verify_failures` 0, `verify_contacts` 0, `verify_respawns` 0, lap
   `None`. That cap is 25,728 of the 131,456 steps this route plan costs at VENOM.

Every class parks at the same face: forward at sample 264 at 126 (VENOM), 148
(FLASH), 180 (RAPIER) and 220 u/s (PHANTOM); reversed at 267 at 124-219 u/s. With a
probe-only no-progress rule (`OAG_ROUTE_PROBE_STUCK=120`) the craft is put past it,
and the far structure fails too: forward, wall contact at 713-724 (the far wedge,
26-177 u/s) and 756-791 (under the descending ramp, 10-84 u/s) at VENOM to RAPIER;
reversed, 8,429 wall ticks pinned at 193-194 at 8-10 u/s (VENOM; 110 at FLASH) and
contact or a rescue at 716-788. Its speed plan is not the input that fails it:
nothing in the plan slows the craft before the ramp, and the hold pulls it down
at any speed that rides the foot inside the 5-unit band.

**The ported original driver gets further, for a reason of ours.** Forced down the
route on slot 0 under the autopilot (`route_original_probe`, VENOM), it rides the
ramp, crosses the bridge, takes off near route 400, lands near 510 and drives on.
The player's track sample is the nearest of every path (`player_step`), so its hold
follows the ring's ramp; an opponent's is its own line's (`field.rs`,
`ai_sample_for`), as the original's is (`Craft_UpdateLapProgress`, `0x08842a18`,
locates with the AI's excluded path, which is path 0 here,
[ai-branch-choice.md](../ghidra/functions/psp-pulse-usa/ai-branch-choice.md#who-honours-the-excluded-path)).
It then meets the far wedge at route 715 on every lap, is thrown to offset +20 and
crawls at 9-11 u/s for about 6 s, and on lap 4 it is eliminated there.

**Verdict**: not drivable on its authored line with today's physics, at any class.
The magstrip hold and the clip are both recovered laws, and the route's track
sample is the one the original's locate would give. Taken together, that says
the original's opponents would be snapped under the ramp too whenever they ride
its foot, and a shipped game would park half its field on Outpost 7. That is
implausible, so the likelier reading is a gap in our chain of hold, locate and
line: the original's opponents may never ride the foot (a lateral law of theirs
we do not have), or its hold or locate differs from ours there. **A hypothesis,
confidence 35**: nobody has watched an original opponent take this road. A line
of ours beside the structures avoids all four faces, but it is chosen, not
measured, and waits on that capture.

The 2026-10-05 note had the craft "parked at route sample 196, about 15 u/s". That
was before `wall::pre_integration_clip` landed (2026-10-06); 196 is the snap site.

#### 2048 and Omega `cathedral`: only the standing start fails

Both routes, every class, both titles: `verify_failures` 0, `verify_contacts` 0,
a completed flying lap (2,402 to 4,090 ticks), and `verify_respawns` 1, which is
the whole failure. That one rescue is on lap 1 at line index 0-3, the merge, 4-17
u/s after the standing start: at the merge the road is above the line point
(+2.13 at route 0's merge, ring 1436; route 1 merges at ring 612 and the road is
still +0.32 above the line two samples on, at ring 614),
with a reset volume 12.6 and 7.0 below. The craft is placed at rest inside the
road, its probes find nothing below, it falls for 32 ticks and the reset volume
rescues it. No racing craft is ever at rest there, and the stretch it drives on
the route (from the lead-in to the merge) has no failure on either lap. The route
plans are drivable; only the verification's start is wrong. **Omega**: checked,
applies. Its re-shipped copy fails the same way at the same indices.

`route_clean` (`crates/raceplay/src/speed_plan.rs`) asks for `verify_respawns == 0`
over both laps. A flying-lap rescue already counts in `verify_failures` and clears
the lap time, so dropping lap-1 rescues before the lead-in from that test changes,
at seed 1, exactly these 16 reference plans and no other. The other hulls' copies
(`hull_routes_for`, `SpeedPlan::adapt`) start at rest at the same merge and are
judged by the same `route_clean`, so they would follow. Today they are never
learned, since the reference is `None`; after the change they cost their adaptation
steps, which the cost board has to count.

#### 2048 `square`: the ring plan never sees the corner it runs wide at

Its ring plan (`OAG_ROUTE_PROBE_RING`) and its routes fail at the same two sites,
all on the ring:

- **FLASH, RAPIER, PHANTOM**: 576-612 wall ticks, all at samples 1591-1671 at 0-52
  u/s. The cause is 950 samples earlier: through 577-641 the craft runs wide at
  153-156 u/s with no plan limit (ceiling infinite), its offset growing from 5.6
  to 14.4 while the corridor's right bound shrinks from 7.1 to 5.5, steering
  -0.55 to -0.82. At 641 it leaves the edge, falls about 20 units onto a lower
  level and lands within the rescue distance. **Nothing counts as a failure**:
  no wall, no rescue, not off the line by distance. It then drives the lower level
  20 units below its line and grinds the walls at 1592 on. The learner lowers the
  ceilings there, 1,092 to 1,660 times, to the 16 u/s floor, and cannot help.
- **VENOM**: 5 wall ticks over the two laps at 3392-3405, 148-162 u/s, left
  unresolved after 14 lowerings.

**Closed 2026-11-11**: the plan counts that lower level as a failure and both
sites verify at every class, on both titles
([above](#a-road-under-the-line-is-a-failure-2026-11-11)).

`route=0`'s lead-in shares the first site. These are on the reference hull
(`RaceSim::plan_reference`, `SimRace::probe_ring_plan`). **Omega**: checked, applies.
Its re-shipped `square` fails at the same two sites (3389-3406 and 1591-1674), with a
different split by class: VENOM 15 and FLASH 4 wall ticks at 3389-3406 only;
RAPIER and PHANTOM add the 1591-1674 site, with rescues and no completed lap. `sol`
is out of scope.

## Each title's craft laws (2026-10-09)

The AI obeys the player's physics, so it has to plan with the craft it actually flies. Wipeout
HD builds its inertia with mass `1.0` where Pulse passes `0.9` (`I_yy` 24 against 21.6), clamps
its steering ramp at the target, and hovers on four probes
([craft-inertia.md](../ghidra/functions/ps3-hdfury-eu/craft-inertia.md),
[hover-four-point.md](../ghidra/functions/ps3-hdfury-eu/hover-four-point.md)). The race seats
those as `oag_title::RaceDefaults::craft_laws` and `hover_rig`; a title with `None` (Pulse,
Pure, Omega, 2048) flies Pulse's (`oag_raceplay::launch_hover::craft_inertia(None)` and
`physics_rig(None)`, and `steer_ramp_clamped` is `is_some_and`, so `false`).

### Census: what the AI assumed

| where | assumed | now |
| --- | --- | --- |
| `crates/ai/src/driver/pace.rs`, `hull_yaw_ceiling` | `I_yy = 1 / YAW_INVERSE_INERTIA`, Pulse's 21.6, for every craft | `body.inertia.y`, the tensor the race seated the craft with |
| `crates/ai/src/plan.rs` (`SpeedPlan::build_within`), `plan/probe.rs` (`drive`) | the ceiling above | `craft.start.body` |
| `crates/raceplay/src/field.rs`, the opponent and autopilot calls | the ceiling above | that ship's own `physics.body` |
| `crates/raceplay/src/start.rs`, the speed plan built in `Race::start` | **the plan's craft had Pulse's two-probe hover and cycling steering ramp on HD**: both were only written by the first tick's `set_hover_caps`, after the plan was built | rig and clamp seated with the inertia, before the plan |
| `crates/gameplay/src/spawn.rs`, `Ship::place_at` | reset the rig and clamp to Pulse's, so the plan's rescues and route plans started at an index flew Pulse's laws (and a live HD respawn until the next tick's `set_hover_caps`) | kept, as mass and inertia already were |

Nothing in `oag-ai` models the steering ramp in closed form: the ceiling is a steady state the
ramp does not change, and the plan steps the real ramp through `oag_physics`. The determinism
probe (`crates/ai/src/probe.rs`) builds its craft from `ShipState::default()`, Pulse's laws, on
purpose: it is an invented scenario and its hash did not move. Out of this lane and unchanged:
`oag-trace`'s two spawns (`crates/trace/src/main.rs`, `box_inertia()`) and
`Setup::headless`'s `None`s, which has no title.

### Pulse is bit for bit

`ship_inertia_at(0.9).y` is the same expression as `1 / YAW_INVERSE_INERTIA`, and
`a_pulse_craft_reads_pulses_ceiling_bit_for_bit` pins the bits. A Pulse craft's rig and clamp
are the defaults `place_at` now keeps. `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
prints the same twelve lines before and after (all twelve clean, `01_Track` 0 respawns).

### What moved on HD, and which change moved it

Ablated: with the plan-state fix alone the HD board below is identical to the full change, so
**the ceiling changes nothing on HD today**. Every HD circuit's speed plan verifies, and a
followed plan overrides the corner model the ceiling feeds. The ceiling still binds wherever no
plan is followed: a route whose plan did not verify, and `corner_target`'s fallback. HD's Feisar
now reads `1.5` rad/s, the yaw rate RPCS3 measures
([hd-handling-ground-truth.md](../physics/hd-handling-ground-truth.md)), where it read `1.667`.

All movement comes from the plan simulating HD's own hover and steering. Measured by
`crates/raceplay/tests/hd_ai_craft_laws_ground_truth.rs` (HD/Fury EU, Venom, Ace, Single Race with
weapons off, 12,000 ticks). Shield starts at 95. The only shield an opponent loses off a wall is
a barrel roll's cost, 14.25 each (`roll_cost` 15 % of 95, `oag_physics::barrel_roll::arm`).

**One opponent alone**, laps 1 (standing start), 2 and 3, wall-contact ticks over the run,
end-of-run shield (no respawns on any circuit, before or after):

| circuit | laps before | laps after | contacts before | after | shield before | after |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Talon's Junction | 47.27 / 41.18 / 41.22 | 47.13 / 41.07 / 41.08 | 0 | 6 | 95.0 | 94.6 |
| Vineta K | 40.32 / 34.27 / 34.28 | same | 0 | 0 | 95.0 | 95.0 |
| Ubermall | 43.18 / 37.17 / 37.22 | 43.00 / 36.97 / 37.00 | 15 | 0 | 93.8 | 95.0 |
| Amphiseum | 53.67 / 47.72 / 47.63 | 53.72 / 47.77 / 47.73 | 0 | 0 | 95.0 | 95.0 |
| Modesto Heights | 43.13 / 37.13 / 36.52 | 42.35 / 37.00 / 36.98 | 0 | 0 | 66.5 (2 rolls) | 80.8 (1 roll) |
| Tech de Ra | 46.28 / 40.23 / 40.23 | 46.25 / 40.22 / 40.22 | 0 | 0 | 95.0 | 95.0 |
| 02 | 42.57 / 36.38 / 36.48 | 42.38 / 36.25 / 36.32 | 0 | 0 | 95.0 | 95.0 |
| 03 | 47.00 / 40.98 / 40.87 | same | 0 | 0 | 95.0 | 95.0 |
| Chenghou Project | 48.23 / 41.43 / 42.08 | 47.55 / 42.08 / 42.10 | 0 | 0 | 80.8 (1 roll) | 66.5 (2 rolls) |
| Sebenco Climb | 51.47 / 45.67 / 45.67 | 51.03 / 45.05 / 45.13 | 11 | 0 | 94.5 | 95.0 |
| Sol 2 | 42.75 / 36.67 / 36.67 | 42.43 / 36.38 / 36.38 | 0 | 0 | 95.0 | 95.0 |
| Anulpha Pass | 42.33 / 37.45 / 36.42 | same | 0 | 0 | 95.0 | 95.0 |

Per lap on Talon's Junction after: 2, 1 and 2 contact ticks, shield at lap end 94.9, 94.8, 94.6
(before: 0 every lap, 95.0). Board total 26 contact ticks before, 6 after.

**The full field** (seven opponents), five seeds each, summed over seeds: wall-contact ticks,
shield the walls charged, and the mean flying lap. No respawns in any run.

| circuit | contacts before | after | wall shield before | after | mean flying lap before | after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Talon's Junction | 642 | 788 | 55.8 | 67.4 | 40.70 | 40.69 |
| Vineta K | 137 | 137 | 16.0 | 16.0 | 34.60 | 34.60 |
| Ubermall | 828 | 777 | 95.7 | 92.9 | 37.39 | 37.11 |
| Sebenco Climb | 1,102 | 895 | 74.8 | 47.6 | 45.63 | 45.00 |

Per seed on Talon's Junction, contacts before / after: 105 / 159, 163 / 168, 126 / 138,
123 / 134, 125 / 189: worse on every seed, so not noise. Ubermall and Sebenco improve on most
seeds and on the sums, and lap 0.3-0.6 s faster. Across the four fields contacts fall from 2,709
to 2,597.

Per lap at seed 1, over the seven opponents: mean lap time, summed contact ticks and respawns,
mean and lowest shield at lap end (shield includes barrel-roll costs). Vineta K is identical
before and after.

Talon's Junction, seed 1, per lap over the seven opponents:

| lap | before | after |
| --- | --- | --- |
| 1 | 47.44s, 6 ticks, 0 resp, shield 94.9 (min 94.7) | 47.49s, 17 ticks, 0 resp, shield 94.8 (min 94.5) |
| 2 | 40.81s, 28 ticks, 0 resp, shield 94.6 (min 93.7) | 40.79s, 30 ticks, 0 resp, shield 94.4 (min 93.5) |
| 3 | 40.80s, 0 ticks, 0 resp, shield 94.6 (min 93.7) | 40.79s, 30 ticks, 0 resp, shield 94.1 (min 92.6) |
| end of run (12,000 ticks) | 105 ticks, 0 resp, shield 93.6 (min 91.9) | 159 ticks, 0 resp, shield 93.0 (min 90.6) |

Ubermall, seed 1, per lap over the seven opponents:

| lap | before | after |
| --- | --- | --- |
| 1 | 44.54s, 36 ticks, 0 resp, shield 92.4 (min 80.8) | 44.11s, 16 ticks, 0 resp, shield 92.7 (min 80.8) |
| 2 | 37.45s, 18 ticks, 0 resp, shield 90.0 (min 66.3) | 36.98s, 9 ticks, 0 resp, shield 88.4 (min 65.6) |
| 3 | 37.32s, 7 ticks, 0 resp, shield 85.9 (min 51.8) | 37.10s, 1 ticks, 0 resp, shield 84.3 (min 50.9) |
| end of run (12,000 ticks) | 159 ticks, 0 resp, shield 80.2 (min 51.8) | 111 ticks, 0 resp, shield 83.0 (min 50.9) |

Sebenco Climb, seed 1, per lap over the seven opponents:

| lap | before | after |
| --- | --- | --- |
| 1 | 52.06s, 24 ticks, 0 resp, shield 92.7 (min 80.8) | 51.39s, 31 ticks, 0 resp, shield 86.6 (min 66.5) |
| 2 | 45.55s, 25 ticks, 0 resp, shield 88.4 (min 66.4) | 45.13s, 2 ticks, 0 resp, shield 84.6 (min 52.2) |
| 3 | 45.75s, 38 ticks, 0 resp, shield 84.0 (min 51.7) | 45.21s, 23 ticks, 0 resp, shield 84.5 (min 52.2) |
| end of run (12,000 ticks) | 132 ticks, 0 resp, shield 75.2 (min 37.1) | 95 ticks, 0 resp, shield 80.0 (min 38.0) |

**So the fix cuts HD wall contact where the old plan was wrong about the craft (Ubermall,
Sebenco), and costs some on Talon's Junction**, where the plan built on Pulse's hover happened
to fly a line with more margin. Talon's lone contacts are 0.4 shield over 200 s. Why, and the
fix: "Tight corners" below.

### Tight corners (2026-10-09)

**Where the lone Ace scraped.** Every one of its 6 contact ticks on Talon's Junction is at racing
line samples 3186-3190, one touch a lap, on a left-hander taken at full throttle: plan target and
ceiling both infinite, speed 114-118 units/s and equal to the plan's own verified pace to 0.1, the
craft 12-14.6 units right (outside) of the line from sample 3117 on, steering ramp at -60 to -82
of 100, yaw rate 1.30-1.35 rad/s.

**Which input is wrong: none of the plan's.** The plan flies HD's own craft and its neutral
verification run laps the corner clean. The race differs in the driver: slot 1's pilot has
commitment 0.938, so `plan_margin` is `sqrt(0.938) = 0.9685` and `plan_slack` gives it
`(1 - 0.9685) / 0.4523 = 0.070` of its character, which spends line bias `0.753 * 0.07 = 0.053`.
Measured: the Ace sits 0.3-0.6 units wider than the neutral driver all through 3080-3190 (lateral
offset at sample 3186: 11.21 against 10.91). With the driver seed set to zero (the neutral driver)
the same race has 0 contact ticks; with the Ace's personality and the default tuning, still 6. So
the plan is clean by under a unit there and any character finds the wall.

**Why it was 0 before.** The plan built with Pulse's two-probe hover and cycling steering ramp
touched this corner itself and learned ceilings of 110-113 units/s over samples 3144-3192 (its
verified pace about 110); the real HD craft then took it 4-8 units/s slower with room to spare. 108
of that plan's 3,448 ceilings were finite against 59 for the correct one. The old margin was an
accident of the wrong craft.

**The field's contacts** on Talon's, five seeds, by line index (bins of 50 samples):

| bin | before the craft-law fix | after it |
| --- | ---: | ---: |
| 2100 | 140 | 112 |
| 2400 | 31 | 12 |
| 2700 | 242 | 304 |
| 3150 | 216 | 341 |
| other | 13 | 19 |
| total | 642 | 788 |

**The fix (`oag_ai::plan`, `plan/clearance.rs`, `driver/planned.rs`).** The verification run marks
a sample *tight* where the hull passed a wall closer than 1.0 unit without touching it: the ten hull
probes (`oag_physics::wall::hull_probes`) lengthened by the margin, counting a hit only where a
contact would react, so floors do not count. Within 200 units ahead of a tight sample a driver
spends none of its level's plan slack, so an Ace holds the plan's line into it. The plan's speeds
do not change, so no plan verifies differently and the probe's committed plan hash did not move.
Traffic still hands character back there. Both numbers are **chosen, not measured**: the margin is
about twice the 0.3-0.6 units measured, and the reach covers the ~170 units over which the Ace's
offset built up before sample 3188. Tight samples: 0-28 of 2,940-4,020 on HD's twelve circuits
(Talon's 21); Pulse at FLASH and PHANTOM 0-73 on most layouts, 130 and 140 of 3,216 on `07_Track`
(4 %).

**Results** (HD/Fury EU, Venom, Ace, weapons off, 12,000 ticks). The lone board: every circuit 0
wall-contact ticks (before: Talon's 6, the rest 0). Talon's Junction laps 47.08 / 41.02 / 41.03
(was 47.13 / 41.07 / 41.08), shield 95.0 at every lap end and at the end of the run (was 94.9,
94.8, 94.6; end 94.6). Ubermall and Sebenco Climb lone rows keep 0 contacts, laps within 0.1 s. The field,
five seeds summed:

| circuit | before the craft-law fix | after it | this fix |
| --- | ---: | ---: | ---: |
| Talon's Junction | 642 | 788 | 808 |
| Vineta K | 137 | 137 | 137 |
| Ubermall | 828 | 777 | 777 |
| Sebenco Climb | 1,102 | 895 | 867 |

Talon's per seed: 152, 172, 138, 129, 217 (was 159, 168, 138, 134, 189). Seeds 1-4 sum 591
against 599; seed 5 is the difference. **The field stays at the regressed number**: its
contacts are where traffic hands character back. Pulse's lone board (`ai_clean_lap_board`, 48
rows, five minutes each): contact ticks 639 to 649, rows with any contact 6 to 9, respawns 3 to
2. `ai_clean_lap_gate`, `speed_plan_ground_truth`, `craft_sticking_ground_truth` (1,806 to 1,819
pair-ticks) and `ram_ground_truth` pass. Pulse's de Konstruct field (`ai_dekonstruct_black_board`,
seeds 1-23, every class, both layouts, weapons on): destroyed 138 to 142, wall-contact ticks
86,765 to 84,889; by class VENOM 15 to 10, FLASH 16 to 15, RAPIER 46 to 46, PHANTOM 61 to 71
(forward 25 to 33). Four cells of `ai_dekonstruct_black_ground_truth` rose by one and their bounds
were raised in a separate commit. Read as seed spread: PHANTOM forward's 25 to 33 is about 1.2
standard deviations for two cells of 161 craft (VENOM forward went 9 to 4 the other way), its
wall-contact clusters are the same, and its deaths stay in the region they were in (samples
2700-2970, 11 to 15).

**Two variants measured and not kept:**

- **Zeroing the traffic term too** near tight samples: Talon's field 505 (57, 129, 95, 145, 79),
  Sebenco 750, Ubermall and Vineta unchanged, lone board all 0. But
  `craft_sticking_ground_truth` read 2,002 overlapped pair-ticks against its limit of 2,000 (1,806
  on main). This is the one variant that met the field target.
- **Lowering the plan at near misses** instead of holding the line (inside `learn`, then as a
  separate pass over a verified plan, kept only if it verified clean): the lone board all 0 and
  Talon's field 587, but Pulse's `ai_clean_lap_gate` failed (`07_Track` FLASH, RAPIER and VENOM
  1.6-2.1 s slower, `14_Track` PHANTOM 353 contact ticks against 336 + 10). As a change inside
  `learn` it also un-verified `06_Track` FLASH and made Sebenco's field 1,471. Slowing for a
  margin costs time wherever Pulse's lines run close to a wall.

Open: the field on Talon's Junction (samples 2700-2749 and 3150-3199) in traffic. The measured
lever is the traffic term near tight samples, bounded by the sticking ratchet.

### A plan per hull (2026-10-13)

Every opponent flies its own team's handling (`oag_raceplay::load::family`,
[`hd-status.md`](../formats/hd-status.md), "Opponents follow the player's hull
family"), and Pulse's eight teams span a turn of 1.30 to 1.80 and two hull widths. A
plan learned on the player's hull carried the default grid's slot 1, Triakis (the
slowest `accelcap` and turn, a 6.0 wide hull), into walls the reference never touched:
36 of `ai_clean_lap_gate`'s 48 rows failed with the field following one plan at the
ratio of the yaw ceilings. **Ours, chosen, not measured.**

**What is built** (`crates/raceplay/src/speed_plan.rs`, `crates/ai/src/plan/adapt.rs`):

1. **The reference**, as before: the player's hull where its plan verifies clean, else
   the most agile AI hull whose plan does. The route plans are learned on its handling.
2. **Every other distinct hull re-learns it** (`SpeedPlan::adapt`): the reference's
   ceilings and takeoff run-ups kept, the braking re-measured on this hull, the plan
   verified as it stands, then up to four whole-window learning passes that lower only
   where this hull fails. Each route plan is adapted the same way. A hull's ring copy
   is built on a thread each natively beside the route plans, and its route copies on
   a thread each once those are in (`oag_thread::par_map`, `par_join`; one after another on the
   web, whose race already starts on a worker), written back in slot order, so the race
   is the same either way.
3. **Followed where it verifies**: no wall on either verification lap and a flying lap
   completed without a rescue. A rescue from the grid is allowed, the underpowered case
   the search itself accepts; without that, Triakis at `01_Track` RAPIER fell back to
   the reference and was rescued short of the jump (samples 330-354) on every lap
   instead of once. A route copy must also touch no wall, as a route plan must.
4. **Otherwise the reference, at its share**: `SpeedPlan::share_for`, the ratio of the
   hull's yaw ceiling to the one the plan was learned on (a plan now records it), in
   corners only, never on a takeoff run-up. Since 2026-10-21 only at a share that
   laps on this hull ([below](#the-fallback-plan-is-verified-2026-10-21)).

**Measured on `ai_clean_lap_gate`** (lone slot 1, Triakis): 36 rows red on one shared
plan, 15 on adapted ring plans, 13 with the rescue-from-the-grid rule and adapted route
plans. A plan searched **from scratch** per hull was also built and measured: 12 rows
red, and better wherever it verifies (`02_Track` RAPIER 0 contact ticks against 290
adapted, `07_Track` RAPIER 2,448 ticks a lap against 2,781). It is not built at race
start because of what it costs.

**Race start, release, three runs each** (a 16-core host; the absolute numbers moved
about twofold between two sessions with the host's load, the ratios did not):

| circuit | main: one plan | a search per hull, threaded | adapted per hull, threaded |
| --- | --- | --- | --- |
| `01_Track` VENOM | 0.34 s wall, 0.45 s CPU | 0.8-1.2 s, 5.3-6.6 s | 1.3-1.4 s, 4.4-4.5 s (main 0.4-0.9 s CPU that session) |
| `02_Track` FLASH | 0.42 s, 0.52 s | 1.5-2.0 s, 7.7-10.3 s | 1.6-1.7 s, 4.9-5.1 s (main 1.0 s) |
| `06_Track` RAPIER | 1.21 s, 1.3 s | 4.9-5.3 s, 29.7-30.8 s | 3.0-3.2 s, 6.2-6.4 s (main 2.4-2.7 s) |

A search per hull is 12 to 24 times main's CPU, and on the web it would run serially.
Decision (2026-10-13): **own-hull plans are computed ahead of the race
and bundled**, in a lane of their own, and adapted plans are what the race builds
meanwhile and the fallback for anything not bundled (a mod, a custom track).

**Pretrained plans per track, and what may ship** (2026-10-13, recorded as
design, not built). Plans can be trained ahead of time for every circuit, **the original
discs' included**, and shipped, so a race only trains on a custom track (on first use,
with an adapted plan as the fallback until then). [`legal.md`](../overview/legal.md)
forbids derived data only "in a form that reconstitutes the original": the line is
between describing the work and reproducing it. So a shipped plan holds **per-sample
values only** (each sample's target speed and ceiling, the takeoff holds, the tight
flags, the verified pace, the braking table, the yaw ceiling it was learned on),
indexed by the circuit's own spline samples, and **no positions, no line geometry,
no sample spacing, nothing else that would rebuild the track's shape**. The plan's
`spacing` field is geometry: it is re-derived from the user's own disc at load, never
shipped. A shipped table would be keyed by title, circuit, class and the hull stats the
plan reads, plus a plan version, and checked against the loaded line's sample count;
a key that does not match trains or adapts instead. This project's own track format
(the Blender add-on's tracks) can ship its plans beside the track with no such limit.

**What a plan cannot fix.** Triakis on `02_Track` FLASH scrapes samples 1614-1636 on
every plan tried: its own search 280 contact ticks, adapted 266, adapted with the
driver's line slack forced to zero 87. Its steering is at full lock from about sample
1500 on every hull; the verifying driver (neutral, seed 0) holds about 14-19 units off
the line there, the race's Ace spends a few per cent of its line character and drifts
to 40 units and the wall. A plan's `tight` mark only sees a wall within a unit, so it
does not hold the line here. Marking samples where the verifier sat at full lock as
tight too was tried: 132 of 3,112 samples tight instead of 24, and 123 contact ticks,
not 0. Open.

**Shield with a raced field** (autopilot player, seven Ace opponents, weapons on,
9,000 ticks, one seed; slots 0-7, main then this branch). **End-of-run** is the pool at
tick 9,000; **per-lap** is the worst single lap's loss per craft:

| circuit | end-of-run, main | end-of-run, branch | worst per-lap, main | worst per-lap, branch | wall contact ticks, main / branch |
| --- | --- | --- | --- | --- | --- |
| Pulse `01_Track` VENOM | 0, 36, 5, 93, 74, 50, 95, 50 | 0, 36, 54, 36, 80, 60, 58, 88 | 41, 35, 42, 5, 13, 38, 28, 47 | 36, 28, 8, 23, 24, 18, 25, 10 | 159 / 305 |
| HD Talon's Junction VENOM | 52, 71, 0, 95, 73, 35, 67, 91 | 22, 52, 0, 94, 61, 95, 90, 92 | 23, 22, 95, 10, 10, 60, 22, 3 | 48, 25, 30, 35, 37, 21, 19, 3 | 179 / 191 |

The player's slot 0 (on the reference plan in both) was destroyed on `01_Track` on
this branch and survived on main: with weapons on, a changed field is a different race.
Slot 1 (Triakis) carries 151 of the branch's 305 contact ticks on `01_Track`.

### The fallback plan is verified (2026-10-21)

Lane `ai-rejudge-after-switches`, opened for `ai_clean_lap_gate`'s `06_Track` RAPIER row,
whose worst median contact rose `154` to `419` when Pulse's magstrip escape was switched on
(the original's law, [airborne-ground-truth.md](../physics/airborne-ground-truth.md#on-verticas-crest-the-original-escapes-too-2026-10-21-pulse-magstrip-hold)).
**The contact was not on Vertica's crest.** A scratch sweep
(`crates/raceplay/tests/ai_contact_where.rs`, `OAG_SWEEP=1`) bins the lone craft's wall
ticks by line sample over the row's 45 perturbed runs (`perturb::BOUND_OFFSETS` by
`perturb::GATE`): none at spline rows `2750`-`2768`. All of it is at samples 770-970 (a long
left-hander after speed pad 4) and, on runs where no plan verifies, at 1230-1250, 1370-1385
and 1840-1870.

**Which plan the lone Triakis follows decides it.** Three modes, by run (escape on):

| Plan followed | Runs | Contact ticks | Best lap |
| --- | ---: | --- | --- |
| None (the reference did not verify): the corner model | 10 | 122-163 | ~2,690 ticks |
| Its own, the reference adapted (`SpeedPlan::adapt`) | 18 | 28-454 | 1,734-1,787 |
| The reference at share 1 (Triakis is the reference) | 3 | 0, 66, 303 | 1,716-1,741 |
| **The reference at its yaw share `0.774`, unchecked** | **14** | **106-846** | 1,839-1,892 |

With the escape held the same modes occur; the unchecked one took 9 of 45 runs, 28-2,390
contact. The escape moves the plan search, not the crest: it changes which runs end on
that path. On it the craft runs samples 800-960 at 137-155 units/s at full lock and
drifts from 15 units off the line to 29 and the wall, where the reference hull's own
verification lap went 160-183. The share scales the plan's *targets*, and the targets there
are 190-270 units/s (the reference never failed there), so a slower-turning hull is held to
no speed it can carry. It was the one plan a race drove that had never lapped on the hull
driving it.

**The change** (`RaceSim::fallback_ring`, `SpeedPlan::verify_at`, `SpeedPlan::at_share`).
Where a hull's adapted ring plan fails, the reference is verified as it stands on that hull:
two laps of the neutral driver at its yaw share, the share left off takeoff run-ups as
`Driver::drive` leaves it. Followed there if it laps touching the wall at most 10 ticks
(`FALLBACK_SCRAPE`, the gate's own contact tolerance); else at the first of `0.96`,
`0.9216`, `0.8847`, `0.8493` of it that does; else at the share whose verification lapped
with the fewest wall ticks; else at the yaw share, as before. Every other path is
bit-identical. **Chosen, not measured.**

**Measured and not kept:**

- **The corner model** where no share is clean: `01_Track` PHANTOM `Eliminated` at offset 0
  (525-559 contact), `07_Track` RAPIER and `14_Track` PHANTOM 180-240 ticks a lap slower.
- **No scrape allowance**: `07_Track` RAPIER's yaw-share verification scrapes 0-7 ticks and
  the race drives it at 0-8; held to clean, it dropped to `0.657`-`0.713` and lapped
  3,000-3,115 ticks against 2,776. `06_Track`'s scrapes 55-94.
- **A deeper ladder** (eight steps to `0.72`): identical results. Below about `0.88` of
  `0.774` the verification stalls in `06_Track`'s gap at 1196-1200 (a 5-sample gap, not a
  marked takeoff): too slow to clear it.

**What it bought**, `06_Track` RAPIER over the 45 runs, before and after:

| | per-offset median contact | worst | summed contact | shield lost per lap (mean) | end-of-run shield (mean) |
| --- | --- | ---: | ---: | ---: | ---: |
| before | 303 419 327 324 122 304 147 146 160 | 419 | 10,371 | 2.07 | 81.7 |
| after | 53 154 153 6 122 123 143 146 57 | 154 | 7,263 | 1.54 | 85.6 |

Of the 14 unchecked runs, 11 now verify at `0.713`-`0.743` and touch the wall 0-6 ticks (one
451, one 36); three find no share that laps and keep the old path. `ai_clean_lap_gate`
regenerated two rows: `06_Track` RAPIER contact `419` to `154`, `14_Track` PHANTOM lap
`2001` to `2098` ticks (+1.6 s, contact unchanged at `272`; 19 of its 45 runs now follow
the reference at `0.657`-`0.743`). Summed contact over the 48 rows 911 to 646. Failures of
the 107 Pulse AI-gate tests per `BOUND_OFFSETS` offset: before `0 0 0 1 1 2 1 2 1`, after
`0 0 0 1 2 2 2 2 1` (median 1 and max 2 both), inside the noise bar. The lone-craft gate
(`race_ground_truth`, VENOM) reads identically, 12 of 12 clean.

**Open:** the three runs with no share that laps (`06_Track`'s gap stalls a slow share);
`14_Track` PHANTOM's slower lap, where a lower share buys no less contact; the route plans
keep the unchecked fallback (`hull_plans_for`'s routes).

## Where this sits

The prerequisites were all done before this landed: the
[racing line and corridor](../formats/track.md), the
[grid](../ghidra/functions/psp-pulse-usa/grid.md) that seats eight craft within
2.4 units of the original's own positions, and a controller of the right shape
already in `oag-trace` (see [autopilot-planning](../tools/autopilot-planning.md);
it is a planning aid and says of itself that it is no claim about the original).

`race::Options::opponents` remains, and now means only "field a grid from a mode
that would not ask for one" - which is what the grid's own ground-truth test
wants. See the M5 `AI` item on the [roadmap](../overview/roadmap.md).

## de Konstruct Black: the field dies where one craft does not (2026-10-03)

**Which file.** **Black is the forward `05_Track`** (`track.vex`) and White the
reversed one, `21_Track` (`track_reversed.vex`). That is what the disc's own
string table says (`21_Track` reads "de Konstruct White", `05_Track` "de
Konstruct Black") and it was **measured live on PPSSPP, 2026-10-03**: the Track
Select entry titled Black started the craft at (-39.86, -16.40, -193.97), ours on
the forward `05_Track` is (-39.57, -16.40, -191.02); the entry titled White
started at (21.98, -17.48, -63.71), ours on `21_Track` is (20.05, -17.40, -67.61).
See [track.md](../formats/track.md#white-and-black). The report that the
AI really struggles with de Konstruct Black was therefore about the forward
`05_Track`, which is the worse field measured below.

**The report, measured** (`crates/raceplay/tests/ai_dekonstruct_black_board.rs`,
`OAG_SWEEP=1`: seven Aces plus the parked player slot, three seeds, 21 craft per
cell, 18,000 ticks, weapons as the mode ships them). Craft **destroyed** of 21:

| class | Black before | Black after | White (reversed, control) |
| --- | ---: | ---: | ---: |
| VENOM | 19 | 15 | 1 |
| FLASH | 19 | 13 | 2 |
| RAPIER | 13 | 11 | 3 |
| PHANTOM | 13 | 10 | 6 |

The lone Ace (slot 1) never died on Black at VENOM and died once at FLASH, which
is why the twelve-circuit gate was green all along. Across every circuit in both
directions (two seeds, VENOM and RAPIER) forward `05` is the worst VENOM field
(13 of 14 destroyed, 37,048 wall-contact ticks against 07's 6,116 and 18 respawns
against 0), and its reversed twin is among the best.

**Mechanisms found, in order of how much they explain:**

1. **The first jump's crest is read as a corner.** `05_Track`'s line has a crest
   bend (curvature 0.0126, a speed target of 124 against a craft doing 127) 20-30
   samples *before* the first unsupported sample, so the driver coasts off the
   ramp. A lone Ace at the pole arrives at 118.9; the field arrives at 105-119 and
   a craft leaving the ground a few units a second short clips the far lip at 204-206
   and loses 70 of its speed. Fixed by `Line::curvature` reading **yaw only** on the
   75 units before a gap of 40+ unsupported samples, and `Driver::drive` skipping
   the caution lift there. Takeoff speeds at VENOM went from 105-119 to 118-134.
   **Chosen, not measured.** The first version marked every gap and silenced real
   corners before `07_Track`'s gap (399 to 708 contact ticks), and the 5- and
   12-sample lips on `06` and `01` took 20-40 more contact ticks for a faster lap.
2. **A wedge at 586-600.** After a bad landing a craft swings across the road and
   ends up 17-29 units left of the line (the corridor is +-10) creeping at 1-3 units
   a second with the throttle full, and the next arrival piles onto it. The stall
   rescue needs under 1 unit a second for 120 ticks, so a creeper waits 800+ ticks.
   **Not fixed.** What did not work, each measured against the field's destroyed
   count and the gate: a speed floor on the yaw demand (10-60 cut 27 to 4-9 over 6,000 ticks but only
   about 4 over 18,000, and cost contact on 07, 10, 16 and 09 and regressed 04
   RAPIER), a lookahead that grows with cross-track error (25-33 against 4), a
   speed cap off the line, steering held straight in the air (the lone Ace then
   needed 4 respawns), a wider stall trigger (the pile forms faster than 300 ticks).
3. **Not causes**, each switched off in turn: craft-to-craft contact, the speed
   pads, weapons (Black's *reversed* twin dies only from them), the personality
   axes (a plain line follower in slots 2, 4, 6 and 7 alone on the circuit dies at
   600-650 as well - slot 1 is the pole, the one grid position that arrives fast
   enough).

**Where it stands.** `ai_dekonstruct_black_ground_truth.rs` bounds the field's
destroyed craft per (class, seed) on both layouts: 64 before, 49 after across the
twelve forward cells, 12 and 12 reversed. `ai_clean_lap_gate`'s four `05` rows moved
(FLASH `Eliminated` to `CleanLap`, 1,700 contact ticks to 140; laps 26-35 ticks
quicker; PHANTOM contact 203 to 232); every other row reproduced exactly, and the
twelve-circuit gate stays all-twelve-clean with `01` and `06` unchanged.
Roughly half the field still dies on Black: the wedge and a second crest at
idx 399-484 (a craft at 250 units a second after a pad flies it and lands wide) are
open.
**Superseded the same day**: the wedge and the field's deaths were one fall into
a pit under the upper road, caused by the line riding a magstrip up the first
jump's ramp; see [below](#de-konstruct-black-the-first-jump-is-a-magstrip).

## de Konstruct Black: the first jump is a magstrip

Added 2026-10-03 (lane `pulse-ai-05`). Ours throughout: every rule below is
**chosen, not measured**, and carries no confidence score; the measurements
are of our own physics on the disc's own collision.

### The walls at 424-637 are a pit, not the circuit

`05_Track` forward's speed plan failed at all four classes, and the search
reported walls at line samples 424-637 that the craft "touches at 15 u/s too".
A per-tick probe of the plan's own drive (`oag_ai::plan::probe`, printed by
`crates/raceplay/tests/ai_plan_probe.rs`) showed the craft **50-77 units below the
line** from sample 200 on. Casting straight down from the line finds the road
3 units under it everywhere from 216, and a second floor 26-81 units further
down from 216 to 576; casting up from the craft finds road 25-75 units overhead.
So a craft that falls short of the first jump (samples 162-210 have no surface
under the line) lands in a pit under the upper road, and the driver's windowed
locator keeps it on upper-line indices while it meets the pit's own walls. The
pit ends at a wall at 586-614, where the craft creeps along it at 1-3 u/s with
the throttle full, 33-50 units from its line point: **the wedge of the section
above is the same fall**. No authored `Reset` volume reaches the pit floor (the
nearest sheets sit 15-30 units above it), and at full throttle the plan's craft
fell short on every lap. (2026-12-11: that second floor is route 1's deck, the
fork's alternate; a craft landing on it is re-committed to route 1, see
[branch choice at a fork](#branch-choice-at-a-fork).)

### Why it fell short: the run-up is a magstrip

The race's lone Ace cleared the same jump on the corner model. The difference
was where it drove: six units right of the authored line, where the ramp from
sample 64 to 154 is `Floor Collision`. The line itself runs up the left two
thirds, which are `Mag Floor Collision`. `oag_physics::maglock` projects the
surface-normal component out of a craft's velocity while it is locked, so over
the ramp's convex top a craft on the strip leaves along the road rather than
with the climb it carried. Measured at full throttle, VENOM: **78 u/s of climb
at takeoff on the line, 87 off the strip**; the first lands 35 units under the
lip, the second on the upper road. Moving the line six units right at sample
110 cleared it with no other change, and the speed pad at 2845 (which the
race's Ace happened to cross, 16.6 units right of the line) does not by itself:
its boost is spent 260 samples before the ramp.

### The changes

1. **The line leaves a magstrip on a takeoff run-up** (`race/takeoff_line.rs`,
   `oag_ai::line_shift::toward`). On every sample `Line::is_takeoff` marks
   whose line point is over `Mag Floor`, the line moves to the nearest corridor
   offset whose surface, and 2.5 units either side of it, is plain `Floor`,
   easing in and out over 120 units; a run-up with no such room is left alone.
   It reads only the collision. **Only `05_Track` forward has such a run-up**
   (32 samples move); every other layout's line is byte-identical.
2. **The corridor stops short of the strip** on every sample the move reached.
   In a field the character a pilot gets back in traffic
   ([above](#what-a-driver-does-with-it)) put craft back on the strip at -5 to
   -8 units; field takeoffs that fell into the pit, VENOM, three seeds, went
   18 -> 7, RAPIER 4 -> 3.
3. **`oag_race::recovery::BENEATH_LINE`**: an opponent on the ground, on a
   supported sample, more than 15 units below its own line point along the
   sample's up is lost, on the distance trigger's own `RESCUE_TICKS` dwell.
   The original's rescues are `Reset` volumes and the four-second airborne
   clock; what it does with a craft in this pit is not known. Measured before
   it was chosen, all 24 layouts, seed 1, 18,000 ticks: a lone Ace at VENOM and
   PHANTOM never spends a tick grounded-beneath; a field of seven trips it 4
   times in 48 races, each a craft knocked onto a lower road (`07_Track` 657,
   `23_Track` 246, 714, 715). Leaving out unsupported samples is load-bearing:
   `25_Track` reversed's drop at 690-740 put a craft that landed early 77
   ticks under the line.
4. **A lower level holds at least 0.96 of the plan's pace within 450 units of
   a takeoff run-up** (`RUN_UP_SHARE`, `RUN_UP_REACH`). A Novice at 0.88 of the
   plan's 128 u/s hit the far lip on every lap at VENOM; the field's takeoffs
   fell short at 119-120 and cleared from 120.4. A floor and not a lift to
   one: at one a Skilled craft landed at full pace at PHANTOM and could not
   brake to its own corner margin after the landing. **It reaches every layout
   with a gap of 40+ samples** (02, 05, 09, 10, 14, 18, 25, 26, 30) and only
   the Novice level (Skilled already holds 0.96). Novice lone on those nine at
   four classes, floor off -> on: dead stops 7 -> 1, rescues 10 -> 1,
   destroyed 3 -> 4; worse rows are `10_Track` PHANTOM (one dead stop, lap
   +64 ticks), `25_Track` PHANTOM and RAPIER (one destroyed each) and
   `26_Track` PHANTOM (one rescue).

5. **A put-back craft lifts on the ramp** when it is too slow to clear the gap
   ([below](#a-put-back-craft-lifts-on-blacks-ramp)).

### A put-back craft lifts on Black's ramp

Added 2026-12-10 (lane `ai-05-ramp-fix`). Ours, measured on our own physics.

**The loop.** On Pulse `05_Track` forward, VENOM, a field of seven at the default
level, 10,800 ticks, four of seeds 1-12 had one craft rescued 12 to 20 times
(seed 12: 20). The loop craft drove their own line (-4 to +2 units across the whole
ramp), so neither the lane, the avoidance pass point nor the charge pass carried them
there. They were put back at line samples 44-51 at about 80 u/s, came into the run-up
(samples 110-160) at 106-108 u/s, left the lip at 115-117 u/s with a 36 degree climb,
peaked at y 67 and struck the far deck's face (x -651; the deck is at y 68), lay upside
down on the lower road (path 1, y 28-34), and the four-second airborne clock put them
back at the same crumb, an identical cycle about every 440 ticks. Over 189 VENOM run-up
entries, a lip speed of 113-119 struck the face, 118.6 and over cleared, and 112 and
under passed under the deck and drove on, as the original's put-back craft does
([leaving-the-track.md](leaving-the-track.md#05_tracks-climbing-jump-the-original-falls-short-onto-the-lower-road-2026-12-10)).
The climb that strikes the face is change 1's: on the strip the same craft leaves
along the road and falls short; with the line not moved off it, the field fell into the
pit again (Beneath rescues on every seed).

**The rule.** The line carries which samples change 1 moved (`Line::with_off_strip`,
`Line::is_off_strip_run_up`). After a plan is settled, `SpeedPlan::build` puts a craft
down at rest at every other line sample from 10 to 100 before such a run-up, as the
race's own rescue closure places one, and flies it at full throttle; each run-up sample
keeps the slowest forward speed of a flight that landed beyond the gap
(`SpeedPlan::clearing`, `plan/clearing.rs`). A grounded craft below that speed on
such a sample lifts (`planned::short_of_gap`); once below, lifting keeps it below to
the lip, so it holds without state. No other layout has such a run-up, so no other plan
or drive changes.

The speed is flown per hull, not read off the line: the line leaves the lip at 21
degrees and the craft at 36, so a ballistic clearing speed off the line's own geometry
came out at 545-600 u/s against the measured 120. Placing the craft at the run-up at a
set speed measured the placement, not the gap: across 20-100 samples of lead-in the
threshold at sample 115 moved 75-171 u/s at PHANTOM. Two rules were tried first and
dropped: a share of the plan's pace (0.90 of it) took VENOM's field 74 -> 11 respawns
but lifted a lone PHANTOM put-back at 129 u/s, 0.59 of PHANTOM's pace, which clears at
full throttle (`ai_clean_lap_gate` 05 PHANTOM median contact 4 -> 48), and turned
`flash_seed_3` red.

Measured: the flown threshold is 107 at sample 110 and 122 at 140 at VENOM; 92 and 121
at FLASH; 82 at 115 and 120 at 140 at RAPIER; 74 and 114 at PHANTOM.

| `05_Track` forward, seeds 1-12, field of 7 | before: respawns (most for one craft) | after |
| --- | --- | --- |
| VENOM | 74 (20) | 16 (2) |
| FLASH | 24 (4) | 20 (3) |
| RAPIER | 33 (4) | 28 (4) |
| PHANTOM | 50 (3) | 48 (3) |

RAPIER's and PHANTOM's respawns are mostly `ResetZone` rescues after full-speed jumps,
before and after. `04_Track`, `13_Track`, `02_Track` and `05_Track` reversed are
identical. The test is `ai_dekonstruct_ramp_ground_truth.rs` (VENOM seeds 6, 7, 11, 12,
at most 3 rescues for one craft; `OAG_SWEEP=1` sweeps a class and seeds).

### What it bought

| | before | after |
| --- | --- | --- |
| `05_Track` forward plans that verify | 0 of 4 | **4 of 4** (9,700-29,000 steps, were ~130,000) |
| Black field destroyed of 21, VENOM / FLASH / RAPIER / PHANTOM | 15 / 13 / 11 / 10 | **0 / 0 / 1 / 3** |
| Black field wall-contact ticks, VENOM | 46,616 | 565 |
| Black field end-of-run shield, VENOM / PHANTOM | 18.4 / 14.5 | 50.7 / 35.9 |
| lone Ace best lap, ticks, VENOM / FLASH / RAPIER / PHANTOM | 2,354 / 2,136 / 1,884 / 1,737 | **2,091 / 1,833 / 1,554 / 1,329** |
| lone Ace wall contact ticks, VENOM / PHANTOM | 68 / 232 | 0 / 0 |
| field dead stops (seed 1), VENOM / FLASH / RAPIER / PHANTOM | 8 / 3 / 3 / 9 | 0 / 0 / 1 / 0 |

On the speed-plan sweep (`ai_speed_plan_sweep.rs`, 24 layouts x 4 classes,
same harness as [above](#what-it-buys)): lone Ace clean **84 -> 87 of 96**,
contact 1,231 -> 949, respawns 1 -> 1, destroyed 1 -> 1; the field (672
craft-rows) clean 151 -> 158, contact 39,804 -> 17,073, destroyed 28 -> 18,
respawns 41 -> 41, per-lap shield lost (field, VENOM, forward) 11.7 -> 8.7,
end-of-run shield 64.6 -> 68.6. Every reversed lone row is unchanged; the
reversed field moved only through the beneath rescue (PHANTOM destroyed 6 -> 4).
Of the nine lone rows still not clean, five are the unverified plans, three are
the verified rows that already touched, and one is `05_Track` PHANTOM's single
rescue at the 428 pad. `race_ground_truth`'s twelve-circuit gate stays twelve
clean; `05_Track` laps 39.2 -> 34.8 s, every other row identical. The
Eliminator finishes 24 of 24 seeds, median 139.03 s (was 139.0).

White (the reversed `21_Track`) is unchanged by all four: its line has no such
run-up, and no White cell moved on the board. The board is
`ai_dekonstruct_black_board.rs` (`OAG_SWEEP=1`), three seeds; the symptoms are
`ai_dekonstruct_symptoms_ground_truth.rs`.

### The report, measured on both layouts

The report ("the AI really struggles with de Konstruct Black - unnecessary slow
driving, and hitting a wall to full stop") is about **this** layout: Black is
`05_Track` forward on the disc's own titles, live on PPSSPP
([track.md](../formats/track.md#white-and-black)). Both symptoms were real
here: with no verified plan the lone Ace drove the corner model 11-23 % slower
than the plan now laps, and the field hit the first jump's lip and the pit's
dead end at full stop (8 / 3 / 3 / 9 dead stops by class, seed 1).

`ai_dekonstruct_symptoms_ground_truth.rs` counts, per craft, **dead stops** (a
wall-contact tick on which forward speed fell from 60+ to 15 or less within 20
ticks), **trough ticks** (on a clean flying lap, under 75 % of the speed the
plan's own verification lap did there) and the best clean lap against the
plan's. A lone Ace on either layout, every class: no dead stop, no trough tick,
best lap 0.0-0.7 % over the plan's. The field: one dead stop in eight cells
(`05_Track` RAPIER at the lip, 207). A Novice at VENOM clears the first jump.

At the lower levels there is no dead stop on either layout now; what slow
driving is left is the level's own handicap: on White (`21_Track`) a lone
Novice or Skilled at PHANTOM spends 1,725 and 1,171 ticks a run under 75 % of
the plan's pace, from `plan_margin`'s corner fractions (0.55 and 0.69) and
`pace_share`. That is a difficulty question, not a fault.

### Still open

- **The 428 pad on Black's upper road** pushes left on a crest: a lone Ace at
  RAPIER flies 43 units left at 157 u/s and touches a `Reset` sheet at 509-511,
  three times in 18,000 ticks - **all after the flag** (it finishes at tick
  6,570; the race keeps running under AI), so not in a race a player sees, but
  the same pad in traffic is untested.
- The field's remaining pit falls are craft arriving at the ramp at 91-108 u/s
  after contact on lap 1; the beneath rescue now puts them back.
- What the original does with a craft in this pit (a PPSSPP capture) was not
  measured.

### After a reset, the relaunch falls short (2026-10-13)

The original's reset relocation landed on 2026-10-13
([reset-relocation.md](../ghidra/functions/psp-pulse-usa/reset-relocation.md)).
A craft that falls is put back on the oldest of its last seven grounded
positions, at `50 + 0.25 *` its last grounded speed. `05_Track` authors no
no-crumb flag around its first jump, so the original lays crumbs up to the lip
too, and a reset sends a craft back 50 to 100 samples before the jump.

Measured on the seven-Ace field, VENOM, seed 1, 18,000 ticks:
- relaunched at 64 to 107 u/s, a craft reaches sample 150 at **107 to 117
  u/s**;
- the jump needs about 120 (above), and a normal pass is 128 to 135;
- so it falls into the pit again or stops on the lip at 206 to 209.

The pose this replaced put a craft at rest on the sample nearest its fall,
often past the jump, which skipped part of the lap. The lone RAPIER Ace that
overshoots off the road at sample 318 (271 u/s) used to come back at 688; it
now comes back at 89 at 113 u/s.

**Re-baselined, by the choice to keep the faithful reset:**
- `ai_clean_lap_gate` `05_Track` RAPIER: 0 -> 16 contact ticks;
- `ai_dekonstruct_symptoms_ground_truth`, field dead stops: VENOM 1 -> 5,
  FLASH 3 -> 5, PHANTOM 1 -> 4; lone RAPIER 0 -> 1;
- `ai_dekonstruct_black_ground_truth` RAPIER seed 2 forward: 1 -> 2 destroyed.

Lion's Den on Pulse physics (`foreign_race_ground_truth`) now gets one lap,
not two: the craft falls off the start jump even at 212 u/s, and the reset
puts it back before that jump at about 86 u/s.

Whether the original's relaunched craft clears this jump is not measured.


## Craft-to-craft bumps cost the field energy

**Since 2026-11-11 a bump charges both unshielded racing hulls `0.035 * |p|`** (halved with weapons off), the
original's law measured live on Pulse PSP
([contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md#measured-2026-11-11-an-unshielded-craft-to-craft-bump-charges-the-energy-pool),
confidence 92), through `oag_physics::damage::apply_pair`. The AI pays it as the player does; nothing exempts a
rival. `RaceSim::pair_shield_lost_of` counts what bumps took per slot, beside `wall_shield_charged_of`.

**What it did to the de Konstruct board** (`ai_dekonstruct_black_ground_truth.rs`, `ai_dekonstruct_black_board`,
`OAG_SWEEP=1 OAG_SEEDS=23`, seven Aces, the player parked, 18,000 ticks, weapons on; the charge switched off
against on, same tree). Craft destroyed over seeds 1-23, forward plus reversed:

| class | no charge | charge | forward | reversed |
| --- | ---: | ---: | --- | --- |
| VENOM | 4 | 6 | 3 -> 2 | 1 -> 4 |
| FLASH | 6 | 9 | 2 -> 2 | 4 -> 7 |
| RAPIER | 19 | 34 | 8 -> 14 | 11 -> 20 |
| PHANTOM | 33 | 72 | 13 -> 33 | 20 -> 39 |
| total | 62 | 121 | | |

That is systematic, not seed spread: the faster classes double. One frozen cell moved (VENOM seed 3 reversed,
bound 0 -> 1: slot 7 dies with walls 5.0, bumps 13.6, the rest weapons). The lone-Ace gate
(`race_ground_truth`) races one craft and cannot see it.

**Where the energy goes.** Over seeds 1-8 the field lost 6,681 pool units to bumps in 181,828 charged
(slot, tick) touches, about **15 per craft per five-minute race** against a pool of about 100. Mean `|p|` per
touch (one charge per pair per tick): VENOM 0.66, FLASH 0.97, RAPIER 1.21, PHANTOM 1.44. The original's one
natural-contact control (one state, Talon's Junction, Venom, weapons off) averaged about 0.5 per **ring record**;
with about 1.96 records per (tick, hull) and the first carrying 1/1.061 of the energy (Result 5's staged runs),
that is about **0.9 per tick's first record**, the figure comparable to ours. So per touch our VENOM field is at or
below the original, not above it (a different circuit, and the 1.96 is pooled over all runs, not per slot). A
per-tick log on 05_Track at VENOM, seed 3, shows the shape: two craft meet at tick 347 (`|p|` 6.3, 0.22 each),
then ride side by side pressing for 20 and more ticks at about `0.06` a tick (`|p|` about 1.7). Charging every
tick of a sustained contact is faithful (the wall leg's graze is the same,
[shield.md](../ghidra/functions/psp-pulse-usa/shield.md)). What the data points at is **how often and how long our
field stays in contact**: 181,828 charged touches over 64 races is about 400 ticks per craft per race. Whether the
original's field holds contact that long was measured afterwards: it does not, and the reason is in
[the field's contact time against the original's](#the-fields-contact-time-against-the-originals). That our
resolver's sustained-contact impulse runs high is not supported by these numbers. **The board above flies this
project's driver** (it never calls `RaceSim::use_original_ai`), not the original driver every race with opponents
flies by default ([which AI flies](#which-ai-flies-2026-10-13)).

## The field's contact time against the original's

**Measured 2026-11-11 (lane `ai-contact-duration`).** A report from play: the field clumps together,
often at the beginning of a race. **Our field holds craft-to-craft contact about twice as long
as the original's, in long side-by-side episodes the original never has, and the original's driver has two
rules that separate touching craft which ours did not run** (both wired since, [below](#the-two-rules-what-keeps-the-originals-craft-apart)). Confidence 85 for the comparison (eight VENOM boots of the
original on two circuits, six of 30 s and two of 3 min, against six seeds of ours per cell), 92 for the two
rules (instruction level plus live).

### The two rules (what keeps the original's craft apart)

Both are in the driver, not the resolver. A craft-to-craft contact appends kind-`1` records to each body's ring
(`Body_RecordPairContact`, [contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md)); a wall
appends kind `0`.

1. **`Ai_PlanLane` pushes the lane away from a touching craft, and only from a craft.** The loop at
   `0x08855224..0x088552b8` walks `body+0x170` for `body+0x370` records and skips every record whose kind word is
   not `1` (`lw v1,0x0(a2)`; `bne v1,t3` with `t3 = 1` at `0x08855204`). For each kind-`1` record it adds `0.2`
   to `driver+0x3b8` when `dot(left, record+0x10 - pos) >= 0`, else subtracts `0.2`; every tick, not only on the
   round-robin tick. **Wall records never push.** `record+0x10` is the midpoint of the two craft (live: racers 5
   and 6 at `x = -670.07` and `-660.34`, the record's point at `-665.20`), so the push is away from the rival.
   Live, the two craft of one contact read push `-0.38`/`+0.38` the next frame (two records each, times the
   `0.95` decay) and `-0.74`/`+0.74` after the second, then decay: their lane targets fan out by most of the
   corridor.
2. **`Ai_SnapToLane` drops the rail on any record, a craft's included** (`body+0x370 != 0`,
   [ai-controls.md](../ghidra/functions/psp-pulse-usa/ai-controls.md#ai_snaptolane-0x088542e4-the-rail)). Live,
   the rail blend (`driver+0x48`) read `0` on 85 to 100 % of each AI's pair-contact frames (seen on the two
   Talon's runs that read the drivers; `--lean` does not) and climbs back at `0.6`
   a second, so after a bump the rail is off for over a second while the push moves the lane.

**Ours runs both, wired 2026-11-11.** `oag_raceplay::original_ai`'s contact summary takes walls for the rail
drop only (`touching`), and `Race::resolve_craft_pairs` adds each resolved pair to both slots' summary: side `+1`
when `dot(left, point - position) >= 0` with `point` the pair's midpoint (`oag_physics::pair::PairContact::point`,
the record's `+0x10`), else `-1`, and `touching`. The next tick's planner pushes `0.2` per count and the rail
drops. **One count per pair a tick**: the original appends about `1.96` kind-`1` records per (tick, hull), and what
makes the second is unread ([contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md), Result 5),
so the push is about half the original's per contact tick until it is. The player's driver is unchanged (its
planner zeroes the push, its rail ignores contact). Before this, the summary was built from the step's
`WallResponse` alone: walls fed the push (which the original never does) and the rail drop, and a resolved pair
fed nothing, so two rivals side by side kept the rail at full blend and pressed. Pinned by
`ai_pair_contact_push_ground_truth` (`oag-raceplay`): two opponents forced side by side push their lane targets
apart, against an undisturbed run of the same seed.

**Other titles.** HD/Fury: the same loop and kind test, read statically (`Ai_PlanLane`, `lwz r0,0x0(r9)`;
`cmpwi cr7,r0,0x1`; `bne` at `0x00101c64..0x00101c6c`, records at body `+0x220` stride `0x50`, count `+0x4a0`;
[ps3-hdfury-eu/ai-controls.md](../ghidra/functions/ps3-hdfury-eu/ai-controls.md#the-planner)), so wired.
2048: the same (`ldr r1,[r7,#0x210]`; `cmp r1,#0x1`; `bne` at `0x8119cce8..0x8119ccee`, count body `+0x410`,
point at record `+0x218`; [vita-2048-eu-v104/ai-controls.md](../ghidra/functions/vita-2048-eu-v104/ai-controls.md#the-planner)),
wired. Omega: inherited from 2048 and HD, not read (the loop is inlined in `AI_UpdateCraft`, and the v107
import's function boundaries do not match the documented `0x012c0480`, so the kind test was not located).
Pure: no push in its sibling driver; its rail drops on a non-zero count at `*(craft+0x8b4) + 0x3b0`, which is
the count `Body_RecordPairContact` (`0x0893403c`, kind `1`) and `Body_RecordContact` (`0x08933fb8`, kind `0`)
both increment, so a pair contact drops Pure's rail too (static, confidence 75;
[psp-pure-usa/ai-controls.md](../ghidra/functions/psp-pure-usa/ai-controls.md#the-rail-position-only)). Wired the same way.

### The numbers

The same scenario on both sides: Pulse PSP, Single Race, weapons on (`g_weapons_enabled` `0x08b30fa8` read `1`),
seven opponents, the player parked on the grid (no input; never the Autopilot), the original at
`g_skill_level` `0` (the profile's AI difficulty, read live) and ours on the original driver at level `0`
(`Difficulty::Novice`, skill the load's ambient value; the two skill scales were not compared). A **contact
tick** is a tick an opponent has at least one craft-to-craft contact: on the original, at least one kind-`1`
record in its ring at the `AiManager_Update` stop (`0x08834b14`, before any driver reads the ring); in ours, the
slot in at least one resolved pair (`RaceSim::pair_contact_ticks_of`). The two agree on a separating pair: the
original's `Body_ResolveContactPair` returns before `Body_RecordPairContact` when the pair separates faster
than `0.5`, and `oag_physics::pair::resolve` returns `None` at the same gate, so neither counts that tick. Counted from GO (the first frame an opponent
moves faster than 5 u/s). Per opponent, mean over the field:

| Circuit, class | Original, first 30 s (boots) | Original, 3 min (one boot) | Ours, first 30 s (seeds 1-6) | Ours, 3 min |
| --- | --- | ---: | ---: | ---: |
| Talon's Junction White (`16_Track`), VENOM | 36.9, 81.1, 11.1, 14.3 (mean 35.9) | 151.3 | 96.8 | 287.8 |
| de Konstruct White (`05_Track` reversed), VENOM | 24.0, 72.3, 57.9, 12.3 (mean 41.6) | 120.7 | 60.1 | 242.3 |
| de Konstruct Black (`05_Track`), VENOM | not captured | - | 52.7 | 262.2 |
| Talon's Junction White, RAPIER | not captured | - | 92.4 | 413.3 |
| de Konstruct White, RAPIER | 4.6, 3.7 (class not confirmed by a read, below) | - | 89.8 | 293.6 |

The first 30 s spread widely on both sides (ours per seed on Talon's VENOM: 25 to 177), so the start alone is
about 1.5 to 2.7 times the original; over three minutes it is twice. **The shape differs more than the total.**
A contact episode is a run of consecutive contact ticks of one opponent:

| | Longest episode | Episodes of 60 ticks or more |
| --- | ---: | --- |
| Original, 30 s runs (6 at VENOM, both circuits) | 69 (one pair, once); else 19 to 48 | 2 craft once, in 6 runs |
| Original, 3 min, Talon's / de Konstruct White (one boot each) | 40 / 56 | none |
| Ours, 3 min, Talon's VENOM, seeds 1-6 | 93 to 343 | 4 to 14 per race, holding 440 to 1,652 ticks |
| Ours, 3 min, de Konstruct White VENOM | 83 to 195 | 2 to 8 per race |
| Ours, 3 min, de Konstruct Black VENOM | 73 to 254 | 4 to 15 per race |

The original's craft touch and part within a second; ours ride side by side for one to six seconds, several
times a race. That is the clumping a player sees.

**The rules, tried in ours (an uncommitted experiment, not wired).** Pair contacts fed into the push (side by
`dot(left, point - pos)`, one or two counts per pair-tick for the original's one or two records) and into the
rail drop, walls into the rail drop only. Same scenario, seeds 1-6, VENOM, per opponent first 30 s / 3 min:
Talon's 96.8/287.8 became 60.6/188.6 (one count) and 52.6/160.8 (two); de Konstruct White 60.1/242.3 became
35.8/142.8 and 33.3/162.9; de Konstruct Black 52.7/262.2 became 35.0/122.5 and 53.0/143.6. The longest episodes
fell to 40 to 206 ticks with 0 to 8 of 60 or more per race. So the two rules close most of the gap, not all of
it: ours with them still sits 1.0 to 1.4 times the original's three-minute count and keeps some long episodes.
At Ace on RAPIER and PHANTOM (16,000 ticks) the count halved too, while craft destroyed stayed within seed noise
(23 against 25 and 21 over 36 races: at Ace the wrecks are mostly weapons).

**The wrecks the bump charge added were this project's driver.** The 62 -> 121 board above never switches the
original driver on; with it (Novice, VENOM and RAPIER, 3 min, 36 races, a wreck latched per tick) no opponent was destroyed, and at Ace
(RAPIER, PHANTOM, 16,000 ticks) 23 in 36 races, most by weapons. This project's driver at Ace in the same harness
holds contact longer still (Talon's VENOM 109.3 in the first 30 s).

**Not measured.** Lateral spacing as a distance (contact time stands in for it); the original on de Konstruct
Black and at a confirmed faster class (the RAPIER walk pressed the class row but no read confirmed the class:
the opponents' mean speed read 107.8 u/s against 99.5 on VENOM); the original at Ace (`g_skill_level` 2); what
holds ours' remaining long episodes (the pair resolver's separating gate and positional correction are already
the original's, `oag_physics::pair`; the original's second ring record per pair-tick is unread,
[contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md), Result 5).

**After the wire (one count per pair-tick).** `ai_contact_duration_board`, seeds 1-6, 10,800 ticks after GO,
original driver at Novice, per opponent first 30 s / 3 min, before -> after:

| Circuit, class | Before | After | Original, 3 min |
| --- | --- | --- | ---: |
| Talon's Junction White, VENOM | 96.8 / 287.8 | 60.6 / 188.6 | 151.3 |
| de Konstruct White, VENOM | 60.1 / 242.3 | 35.8 / 142.8 | 120.7 |
| de Konstruct Black, VENOM | 52.7 / 262.2 | 35.0 / 122.5 | not captured |
| Talon's Junction White, RAPIER | 92.4 / 413.3 | 45.5 / 231.3 | not captured |
| de Konstruct White, RAPIER | 89.8 / 293.6 | 42.3 / 114.5 | not captured |
| de Konstruct Black, RAPIER | 61.2 / 224.2 | 28.1 / 103.5 | not captured |

The VENOM rows reproduce the experiment above to the digit. The longest episode per race fell from 73-343 to
44-162 ticks on the VENOM cells, with 0-8 of 60 ticks or more per race (was 2-15); Talon's RAPIER keeps one
739-tick episode on one seed (2,077 before). No opponent was destroyed on any cell, before or after (original
driver). This project's driver (`OAG_AI=ours`) is untouched by the wire: its board reproduces to the digit,
with 16 destroyed on Talon's RAPIER and none elsewhere, before and after.

On Omega's Amphiseum reversed (Flash, `omega_original_ai_ground_truth`) the push moved the field's history: two
respawns, both after a weapon hit (slot 3 hit at tick 5459, off at 5497; slot 7 hit at 8477 on the descent with
no craft contact, the wall at 8516 at 213 u/s, a stall against it, off at 8569). The second is 92 ticks after its
hit, past the test's 60, so that circuit's window is 100. Taking walls out of the push alone leaves one respawn
(slot 3, 38 ticks after a hit).

**Reproducing.** The original: `scripts/psp-ai-contact-field.py --restart --lean --frames 2300` on a weapons-on
Single Race (`psp-drive.py menu --single-race --weapons-on --unlock [--track-down 8]`), then `--summary <log>
--window 1800` (or `10800`); one stop a frame at `AiManager_Update`, about 19 frames a second with `--lean`. Ours:
`OAG_SWEEP=1 OAG_SEEDS=6 OAG_CLASSES=venom OAG_TICKS=10800 cargo nextest run -p oag-raceplay --run-ignored all
--no-capture -E 'test(ai_contact_duration_board)'` (`OAG_AI=ours`, `OAG_DIFFICULTY=ace`, `OAG_LEVEL` as its
docs say).

## Preferred lanes and lane changes (`Tuning::lanes`)

Our own design, opt-in: `oag_ai::Tuning::lanes` is `None` by default, and every
committed determinism reference (`crates/ai/tests/determinism.rs`, the gameplay
and physics gates) is the driver without it. A caller that wants a field spread
over the road rather than queued on one line sets an `oag_ai::Lanes`:

- **A home lane per driver**, drawn off its seed and pushed toward the edges
  (a signed square root of a uniform draw), so a small field still uses the
  corridor's width.
- **Holds and changes.** Each driver holds a lane for `hold` ticks (its own
  draw from the span), then for `change` ticks eases (smoothstep) to the next:
  with chance `away` a new lane drawn the same way, otherwise home.
- **No state.** A lane is a pure function of the driver's seed and its phase
  through `noise::roll` (streams 20 to 23), so a driver carries no lane field,
  the trajectory hash is untouched while lanes are off, and a replay needs
  nothing new.
- **Spent on top of the personality.** The lane, in `-1..1`, is scaled by
  `reach` and by the room on its side of the corridor frame (`frame.room`) and
  added to the drift offset the personality already steers by.
- **Safety first.** Near a tight wall or into a diving approach it yields to the
  plan's traffic share (`planned::lane_share`, the safety half of the plan's
  slack; the level half is not applied, a lane is not a handicap).

Tests: `lanes::tests` (a lane stays in `-1..1` and moves at most `0.05` a tick;
eight drivers' homes spread wider than `1.0` and each changes lane within 8,000
ticks) and `determinism::lanes_are_off_by_default_and_deterministic_when_on`
(the `Field` scenario repeats bit for bit with lanes on, and moves off the
lanes-off trajectory; with `lane_offset` forced to `None` it fails). With lanes
off, `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
and `craft_sticking_ground_truth` print the same before and after the change.

Measured on a three-craft figure-eight with `reach 0.55`, `hold 360..720`,
`change 90`, `away 0.6` (ticks 600 to 7,200, seed 4): the spread of the craft
off their shared line went from a standard deviation of 1.2 units to 4.7, with
wall-contact ticks per craft 9, 3 and 13 (`reach 0.85` spread further but put
craft on the wall 21, 14 and 38 ticks).

## At a gate that is shut

Since 2026-12-28, on track files whose collision moves
([moving-collision.md](../physics/moving-collision.md#in-a-race)). No original has one, so all of
this is ours and every number is chosen. Code: `crates/raceplay/src/movers/gates.rs`.

**What a driver knows.** At the start of a race every line a driver may follow, the ring's and each
route's, is looked along for parts that take the road away: a wall across it (three places across,
two heights), or a floor under it that is not always there while no still floor is. For each such
gate a table says for every tenth of a second of its animation whether it is shut. A driver looks
its arrival up in that table, as somebody would who has raced the circuit before. A gate on a
trigger is known by the orders it has had so far, and one on its way back by the same table read from
the end. What somebody will order next, no driver knows.

**What it does.** The law sits after whichever driver flies, ours, the original's or an autopilot,
and only takes throttle away and puts airbrakes on. The craft brakes with its own physics.

- Open from 12 ticks before it would be there until 18 after it is past: nothing changes.
- Else it goes no faster than it can stop from, 22 units before the gate, at 45 units a second
  squared, and no faster than brings it there as the gate opens.
- Behind another craft that waits in its lane it stops 24 units short of it.
- A craft that waits has no throttle on, so the stall rescue does not count it. At a gate that only
  a trigger can still open the count runs, and after 20 seconds the craft is rescued as stuck. A gate
  that gives way opens before that, after 15 seconds or its author's own time
  ([moving-collision.md](../physics/moving-collision.md#in-a-race)); where that time is longer than
  15 seconds, the rescue comes 5 seconds after it. The count starts again as the gate is told to move:
  a craft that sets off with it running would be over the 2 seconds that hold everywhere else, and
  be put back at an opening gate.

**At a fork.** The coin is thrown as always. If the way it gives has a gate the craft would have to
wait at, and another way that is offered has none and is at least 45 ticks sooner up to where all of
them meet again, the draw changes to that way. It is looked at when the coin is thrown and in every
tick up to 330 units before the split, also by a craft that is on its route's line already. Nearer
than that it stays with what it has. On a pre-fork path shorter than 330 units the coin's own tick
is therefore the only chance. A mod's preferred route takes the draw's place up to the same
distance, and is passed over while it is shut.

**The plans** (`oag_ai::SpeedPlan`, the lines, the take-off lines) are made on
`CollisionWorld::for_plans`: moving walls left out, moving floors as they start.

Not understood: a lift that has to be ridden, and a shut gate behind a trigger that no craft enters
(the track's reader warns about it). An opponent at such a gate is not rescued any more after the
fifth rescue in a row (`RESPAWN_GIVE_UP`), and stands there until the gate opens.

## Tuning sweep tables

The evidence behind `oag_ai::Tuning`'s swept constants, moved here from the
field doc comments in `crates/ai/src/driver/tuning.rs`. Every number is this
project's own measurement of this project's own controller (chosen, not
measured against the original).

### `look_speed`

Swept by `sweep_look_speed` and `sweep_rate_gain` in
`crates/raceplay/tests/ai_look_sweep.rs`: a lone Ace, twelve forward circuits,
18,000 ticks each, against the two committed field fixtures (tuned through
`Difficulty::tune` as `Race::start` does). `rate_gain` was swept first and
ruled out: at `10.0` and `20.0` the loop is already saturated at full lock, and
`opponent_weapons_ground_truth`'s floors fail (worst opponent shield `0.00`).

| value | 13 end shield | 07 end shield | solo total | field mean | field worst |
| --- | --- | --- | --- | --- | --- |
| 0.35 (old) | 6.52 | 0.00 | 705.68 | 0.90 | 0.70 |
| 0.33 | 17.86 | 0.00 | 774.28 | 0.86 | 0.75 |
| 0.32 | 24.17 | 0.00 | 788.97 | 0.83 | 0.54 |
| **0.30 (shipped)** | **39.07** | **0.00** | **863.10** | **0.73** | **0.00 (fails 0.45)** |
| 0.25 | 59.50 | 0.00 | 932.20 | 0.92 | 0.67 |
| 0.22 | 67.55 | 0.00 | 937.78 | 0.66 (fails 0.70) | 0.20 (fails 0.45) |
| 0.20 | 63.45 | 0.00 | 934.48 | 0.68 (fails 0.70) | 0.00 (fails 0.45) |
| 0.15 | 58.02 | 0.00 | 914.41 | 0.85 | 0.50 |

Re-swept 2026-09-07 after `oag_physics::pair::overlap`'s correction. The solo
columns (`13`, `07`, total) reproduce to the digit: a lone craft never touches
the narrowphase. The two field columns are a single seed (`SEED = 1`) and moved:
at `0.30` the corrected contact tie-break seats an opponent inside a Plasma
blast, so `worst` reads `0.00`. Over 16 seeds
(`crates/raceplay/tests/weapon_floor_sweep.rs`, `sweep_worst_shield_over_seeds` and
`sweep_lap_completion_over_seeds`):

| value | mean-of-means shield | mean-of-worsts | seeds with a depleted craft | seeds with short opponent laps |
| --- | --- | --- | --- | --- |
| 0.30 | 0.68 | 0.32 | 2/16 | 2/16 |
| 0.22 | 0.72 | 0.38 | 2/16 | 2/16 |
| 0.20 | 0.71 | 0.30 | 3/16 | 3/16 |

No field column separates `0.22` or `0.20` from the shipped `0.30` any more, so
the original reason for `0.30` (distance from the field-floor cliff) is gone.
On solo evidence alone `0.22` is the best row. **The constant was not moved**:
the field board was the guard against a value that scores well solo and wrecks
a race, and nothing has replaced it for a tuning regression.
`opponent_weapons_ground_truth` is now deliberately coarse and is not an AI
tuning guard. `07_Track` ends at `0.00` shield at every value (per-lap loss
falls from 28-30 to 22-25 at `0.30`); that is the damage-charging model's
wall-grind, not convergence.

### `max_turn_rate`

Was `1.2`, which bound a real corner on Talon's Junction: the craft sat below
its speed target and never braked, yet drifted from 18 units inside the line to
30 outside. A 57-unit lookahead at 30 units off asks for about 2 rad/s, and the
clamp held it to 1.2 while the craft achieved 1.08. Swept on `16_Track`, a
minute a run, seven craft:

| value | worst excursion | mean off line | mean speed |
| --- | --- | --- | --- |
| 1.2 | 36 | 7.5 | 114 |
| 1.6 | 27 | 6.0 | 122 |
| **1.8** | **24** | **6.0** | **122** |
| 2.2 | 29 | 6.1 | 122 |

It flattens either side of 1.8: a constraint that has stopped binding. This is
a permission only. Until 2026-09-12 it was also the kinematic corner limit in
`pace::corner_target`, wrong for every craft (hull ceilings are 1.204 to 1.667
rad/s, `oag_physics::forces::YAW_INVERSE_INERTIA` and `<Turning amount>`); that
job is now `pace::hull_yaw_ceiling`'s. The flat table is evidence about the
permission, not that 1.8 was ever the right corner limit. See "The clean-Ace
board".

### `lateral_accel`

Was `55.0` until 2026-08-11, reported from play as "my craft is faster than the
AI": an opponent spent 45 per cent of a real race off the throttle. Swept on
`16_Track`, a minute a run, seven craft:

| value | mean speed | off throttle | furthest off the line |
| --- | --- | --- | --- |
| 55 | 90 | 45% | 28 |
| 130 | 113 | 16% | 32 |
| **180** | **116** | **8%** | 36 |
| 220 | 99 | 4% | 46 |

Re-swept at 260 on 2026-08-12. The first sweep ran on a build where craft fell
through the track (the respawn count did not respond to grip). With the hover
fixed (`oag_physics::hover::sweep`, `FAST_PROBE_SPEED`) all twelve circuits lap
cleanly. A lone Ace, every circuit, five minutes each:

| value | clean laps | recoveries | mean clean lap |
| --- | --- | --- | --- |
| 120 | 12 | 1 | 43.5s |
| 180 | 12 | 2 | 40.3s |
| **260** | **12** | **2** | **39.2s** |
| 340 | 12 | 8 | 39.1s |
| 440 | 12 | 5 | 39.2s |
| 560 | 11 | 6 | 38.1s |
| 700 | 11 | 9 | 38.0s |

260 is the knee: 340 buys 0.1 s and quadruples the recoveries. Lap time keeps
falling past 560 only because a recovered craft's lap does not count. Harness:
`sweep_grip` in `race_ground_truth.rs`, `#[ignore]`d and gated on `OAG_SWEEP`.

### `curvature_span`

`Line::max_curvature` is called with half the lookahead as its span, so at
80 units/s `Line::curvature`'s chord triple covers about 72 units. A shorter
corner is averaged with the straights either side: `07_Track`'s tightest arc
(about 50 units) reads 0.0155-0.0186 against a local 0.047, 2.5-3x under, with
its peak thirty samples early.

`sweep_curvature_span` in `crates/raceplay/tests/ai_span_sweep.rs` reports two
boards. **Solo**: a lone Ace over twelve forward circuits, 18,000 ticks each,
shield retained rather than lap time (`07_Track` banks 49.8 s while shedding
34-35 shield on a wall). **Field**: the two committed field fixtures, with
`untimed` (opponents past lap 2 with no lap time, must be zero) and opponent
shield after a minute (floors 0.70 mean, 0.45 worst).

| span | solo total | resp | clean | mean lap | 07 laps | untimed | field mean | field worst |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | 689.31 | 3 | 11 | 43.6s | 4 | - | - | - |
| 5 | 738.77 | 1 | 12 | 43.3s | 4 | 0 | 0.90 | 0.63 |
| 6 | 726.01 | 1 | 12 | 42.8s | 4 | 0 | 0.78 | **0.29** |
| 7 | 715.32 | 1 | 12 | 42.7s | 4 | 0 | 0.78 | **0.25** |
| 8 | 709.29 | 7 | 11 | 43.5s | 4 | **1** | 0.91 | 0.78 |
| 9 | 709.51 | 1 | 12 | 42.7s | 4 | 0 | 0.83 | **0.35** |
| 10 | 725.91 | 1 | 12 | 42.8s | 4 | **1** | 0.84 | **0.41** |
| **11** | **705.68** | **1** | **12** | **42.7s** | **4** | **0** | **0.88** | **0.64** |
| 12 | 704.18 | 1 | 12 | 42.6s | 4 | 0 | 0.90 | 0.63 |
| 13 | 675.59 | 1 | 12 | 42.5s | 4 | **1** | 0.91 | 0.81 |
| 14 | 688.94 | 1 | 12 | 42.4s | 4 | 0 | 0.83 | 0.45 |
| 15 | 683.72 | 1 | 12 | 42.4s | 3 | 0 | 0.87 | 0.69 |
| 16 | 669.70 | 1 | 12 | 42.2s | 3 | 0 | 0.84 | 0.57 |
| 18 | 649.39 | 1 | 12 | 42.2s | 3 | 0 | 0.93 | 0.78 |
| 20 | 660.42 | 1 | 12 | 42.2s | 3 | 0 | 0.88 | 0.77 |
| 25 | 620.39 | 1 | 12 | 42.0s | 3 | 0 | 0.86 | 0.76 |
| 32 | 620.28 | 1 | 12 | 42.2s | 3 | - | - | - |
| none | 613.52 | 1 | 12 | 42.2s | 3 | 0 | 0.83 | 0.50 |

Ten was chosen first on the solo board alone and turns two green field tests
red: a span can be clean on twelve solo circuits and still wedge a craft shoved
by seven others, which the ordinary `just` gate does not run. The criterion,
in order:

1. Hard gates: twelve clean circuits, solo respawns at most the baseline's 1,
   `13_Track` end shield above its 2.90 baseline, both field tests green. That
   admits `none`, 5, 11, 12, 15, 16, 18, 20, 25.
2. A band from the line's geometry. Below about 7 all three chords can fall in
   one path segment (every circuit has two seams shaped `0.30, 0.11, ~7.0`
   units, samples 0.89-1.77 apart), so sample spacing reads as curvature. Above
   about 15 the triple (`3 * span`) cannot resolve `07`'s 50-unit arc and `07`
   dies on lap 3 again. That leaves 11 and 12.
3. Maximise solo total: 11 over 12 by 1.5 shield on a board of twelve, which is
   a tie-break and nothing more.

11 and 12 pass the field gate because a craft happened not to wedge. The field
worst clusters (`{6,7}` 0.25-0.29, `{9,10}` 0.35-0.41, `{5,11,12}` 0.63-0.64):
one craft switching basins, and the basin is not a property of the span. `None`
is kept so the uncapped row stays re-runnable.

Recorded 2026-09-12: every row above evaluated `pace::corner_target`'s
kinematic limit at `max_turn_rate`'s 1.8, now the flown craft's own hull
ceiling, so the sweep measured a different function from the shipped one.
Nothing is broken (both field tests were green at eleven, checked), but the
choice wants re-establishing with the estimator change the Outpost 7 thread
names.

### `curvature_chord`

Separating the chord from the walk step is the only untried axis on the
estimator: the span's value was swept three times, and it was never known
whether a short chord costs resolution or sampling density. Swept 2026-09-12 on
the current tree with `sweep_curvature_span`'s field columns (`worst` is
`opponent_weapons_ground_truth`'s floor, `0.45`):

| chord | step | solo total | respawns | clean | mean lap | field worst |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **11** | **11** | **907.97** | **1** | **12** | 43.6s | 0.57 |
| 4 | 4 | 860.75 | 3 | 11 | 44.4s | 0.80 |
| 6 | 6 | 830.42 | 2 | 11 | 43.6s | 0.74 |
| 8 | 8 | 827.14 | 11 | 10 | 44.6s | **0.38** |
| 4 | 11 | 844.01 | 5 | 11 | 44.7s | 0.54 |
| 6 | 11 | 815.53 | 10 | 10 | 44.4s | 0.59 |
| 8 | 11 | 798.39 | 10 | 10 | 44.4s | 0.63 |

Every shortening is worse than `11`, coupled or decoupled, so the short chord's
cost is resolution, not sampling density. Decoupling repairs one thing (chord 8
at step 11 lifts the field floor from `0.38` to `0.63`) and buys nothing solo.
This retires the chord-length theory of the understatement. The defect is real
(the windowed reading is 1.66x/1.85x under the true apex and reports a hairpin
as opening at full lock into a wall), but neither knob fixes it. What is left
is a different estimator. See `Line::max_curvature_stepped`.

### `trail_deadband`, `trail_gain`, `trail_saturation`

All three moved on 2026-09-11 (`trail_deadband` `0.15` to `0.05`, `trail_gain`
`1.2` to `3.0`, `trail_saturation` `0.85` to `0.7`). At the old values the
deadband sat only `0.02` rad/s below the turn-rate error that `0.85 /
rate_gain` (`0.17`) implies, so almost nothing was left to turn into a command:
on a live `--race --autopilot` run of Talon's Junction's U-turn the
differential peaked at 7.67 of the airbrake's `0..=100` range, 19 engaged ticks
at mean magnitude 4.6. Three `trail_saturation` points on the same run and the
real-disc regression
`opponent_weapons_ground_truth::a_field_racing_with_real_pads_does_not_mine_itself_to_death`:

| `trail_saturation` | engaged ticks | mean magnitude | mean-of-means energy | depleted |
| --- | --- | --- | --- | --- |
| `0.85` (old) | 19 | 4.6 | 0.67 | 0 |
| `0.6` | 58 | 23.9 | 0.58 | 3 |
| **`0.7`** | **41** | **25.2** | **0.67** | **1** |

`0.6` engages longer and no stronger but costs the field test's energy floor.
`trail_deadband` and `trail_gain` hold the magnitude in the 20s at every point;
only saturation decides how much of the corner reaches it. Zero respawns on
the live run at every point.

### `trail_peak_decay`

`1.0` latches `Driver::peak_curvature` for the whole race, which was a bug:
`pace::track_peak_curvature` resets it when curvature falls to
`trail_curvature_floor`, but `07_Track`'s smallest windowed curvature is
`0.00127` against a floor of `0.00100`, so the reset never fires. The mark
became a running maximum latching on the tightest corner, the exit gate then
rejected 74.8 % of ticks and the differential fired on 3.78 %. A leak makes
"exit" mean "opened up since the tightest point recently" (at `0.99` the mark
halves in about 69 ticks).

It ships at `1.0` anyway: the leak works as a mechanism and does not pay.
`sweep_trail_peak_decay` over the 48-row board, lone Ace, charge capped at each
row's pool:

| decay | contact ticks | charged | end pool | respawns | eliminated | clean laps | mean lap |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **1.0** | **10,924** | **2,277.3** | **2,191.6** | 35 | **11** | 44/48 | 38.88s |
| 0.998 | 14,228 | 2,373.4 | 2,057.1 | 40 | 10 | 44/48 | 38.95s |
| 0.995 | 13,902 | 2,317.3 | 2,129.6 | 34 | 12 | 43/48 | 38.76s |
| 0.99 | 14,973 | 2,339.5 | 2,112.7 | 34 | 12 | 43/48 | 38.72s |
| 0.95 | 13,917 | 2,302.2 | 2,181.8 | 34 | 11 | 45/48 | 38.72s |

Every leak value costs contact ticks and end shield and buys 0.16 s of mean
lap. On `07_Track` the differential goes from 3.78 % to 11.58 % of ticks and the
board gets worse. The differential is spent reactively (once
`trail_saturation` says steering ran out of authority) and `pace::trail` "cuts
lateral grip exactly as hard as holding both sides would", so spending it
without banking the higher corner speed it permits (`v = omega_steer / (k - C)`,
which `pace::corner_target` does not do) is pure loss. `1.0` is not an
endorsement of the latch: it is the value that changes no behaviour until the
differential becomes a plan.

### Evidence moved from raceplay comments (dated measurements)

- **The route's mouth (2026-10-05, `fork_trace`):** on `05_Track` a Novice holding the far side of the route's corridor rode the ring's take-off ramp at route sample 112, flew a second, and met the divider at 161, every lap; an Ace field lost two craft there. `narrow_the_mouth` (`crates/raceplay/src/routes.rs`) answers it.
- **Airborne craft are not scored against the routes (2026-10-05):** scoring a craft that is airborne between two routes flipped it between them every tick across `05_Track`'s first jump (328 switches in one five-minute run).
- **A stall without a wall touch is neither failure nor respawn (2026-10-05):** `07_Track`'s centre ramp does this to our craft; a route that stalls clean without completing its verification lap gets no plan.

## Ours against the original, head to head

Measured 2026-12-12, release build, `main` ffe5e9236, **measured against this
engine's recovered original driver** (`oag_ai::original`, through
`RaceSim::use_original_ai`), not against the game running in an emulator. Board:
`crates/raceplay/tests/ai_head_to_head_board.rs` (`#[ignore]`d, `OAG_SWEEP`).
No driver was changed.

```sh
OAG_SWEEP=1 OAG_SEEDS=16 OAG_ELIM_SEEDS=16 OAG_REQUIRE_GAME_DATA=1 \
  cargo nextest run --release -p oag-raceplay --test it_a_g --run-ignored all \
  --no-capture --test-threads 6 ai_head_to_head_board
```

About 8 minutes for the whole board (one test per circuit and class, 14; three
`floor_*`; two `eliminator_*`). `OAG_NO_PLAYER=1` switches the parked player off,
so the original's rubber band reads the pack's middle instead.

**Setup.** Single Race, the default difficulty (`Difficulty::default()`, so the
original flies its `level()` rung, `use_original_ai(None, level)` as
`oag_game::ai_choice` does for a free race), the player parked on an empty
input, the 7 opponents measured, 16 seeds per cell (a seed re-draws the roster
and the field's rolls; both drivers fly the same seed). A race ends when every
opponent has finished or is wrecked. Ours never calls `use_original_ai`. Every
row prints `original=true/false`: a refused call is printed, never flown as ours
twice. Pure's circuits are flown with Pulse's craft, as the Pure campaign in
Pulse races them.

**Columns.** *best lap*: the fastest lap of any opponent over the 16 seeds.
*mean lap*: mean of every completed opponent lap (the `sd` is over the 16
per-seed means). *finished*: opponents that crossed the line of 16 x 7.
*wall ticks* and *craft ticks*: per race, ticks any opponent touched a wall /
another craft, summed over the 7, mean over seeds. *elim*: opponents wrecked and
not finished, summed over seeds (the Eliminator's is deaths). *resp*: respawns,
summed. *lost*: shield taken per opponent per race by source: walls (charged),
craft contact, weapons. *end shield*: shield pool at the run's end, mean per
opponent; the board also prints the shield at each lap's end (`per-lap`) on
every `ROW`, which is the same pool at three earlier instants and never
comparable with the end value, because a craft that later takes a missile
or is wrecked changes it. A 2048 pool is larger than Pulse's, so its numbers sit
above 100.

| cell | driver | best lap s | mean lap s (sd) | finished | wall | craft | elim | resp | lost wall / craft / weapon | end shield |
|---|---|---|---|---|---|---|---|---|---|---|
| Pulse 01 VENOM | original | 35.18 | 40.03 (0.71) | 111/112 | 29 | 1283 | 1 | 0 | 1.8 / 11.0 / 34.3 | 70.0 |
| Pulse 01 VENOM | ours | 30.90 | 35.98 (0.30) | 106/112 | 110 | 2822 | 6 | 0 | 3.3 / 11.4 / 31.7 | 65.8 |
| Pulse 01 PHANTOM | original | 25.15 | 29.39 (1.61) | 106/112 | 79 | 1110 | 6 | 0 | 4.4 / 16.7 / 39.0 | 61.7 |
| Pulse 01 PHANTOM | ours | 21.17 | 24.42 (0.29) | 100/112 | 243 | 2893 | 12 | 0 | 10.3 / 21.6 / 28.8 | 70.9 |
| Pulse 05 VENOM | original | 36.15 | 43.84 (2.71) | 112/112 | 52 | 1010 | 0 | 33 | 3.4 / 9.2 / 25.9 | 77.3 |
| Pulse 05 VENOM | ours | 32.95 | 37.59 (0.34) | 111/112 | 50 | 2354 | 1 | 11 | 1.5 / 9.6 / 23.8 | 72.1 |
| Pulse 05 PHANTOM | original | 23.93 | 31.15 (2.13) | 109/112 | 128 | 948 | 3 | 22 | 10.1 / 12.3 / 34.5 | 64.5 |
| Pulse 05 PHANTOM | ours | 21.93 | 24.87 (0.27) | 108/112 | 133 | 1746 | 4 | 20 | 5.2 / 13.9 / 22.9 | 74.0 |
| Pulse 13 VENOM | original | 37.15 | 46.41 (3.78) | 108/112 | 26 | 1802 | 4 | 129 | 4.4 / 13.3 / 38.8 | 68.4 |
| Pulse 13 VENOM | ours | 34.58 | 40.01 (0.27) | 110/112 | 99 | 4121 | 2 | 2 | 3.3 / 17.4 / 28.6 | 60.8 |
| Pulse 13 PHANTOM | original | 29.05 | 34.90 (2.93) | 100/112 | 99 | 1444 | 12 | 112 | 9.1 / 19.9 / 54.1 | 54.4 |
| Pulse 13 PHANTOM | ours | 29.27 | 33.47 (0.26) | 95/112 | 132 | 5543 | 17 | 0 | 3.8 / 40.5 / 18.7 | 66.5 |
| Pulse 16 VENOM | original | 41.40 | 47.25 (1.64) | 108/112 | 16 | 1738 | 4 | 0 | 0.4 / 13.5 / 42.2 | 67.7 |
| Pulse 16 VENOM | ours | 38.00 | 42.83 (0.31) | 103/112 | 102 | 2895 | 9 | 0 | 2.5 / 11.3 / 41.4 | 63.6 |
| Pulse 16 PHANTOM | original | 27.77 | 36.50 (2.09) | 96/112 | 51 | 2122 | 16 | 0 | 2.7 / 24.3 / 66.3 | 54.5 |
| Pulse 16 PHANTOM | ours | 27.13 | 30.47 (0.23) | 96/112 | 294 | 4656 | 16 | 0 | 6.1 / 27.4 / 37.7 | 63.7 |
| 2048 cathedral VENOM | original | 58.50 | 70.11 (4.76) | 96/112 | 150 | 1984 | 16 | 0 | 2.4 / 14.8 / 53.1 | 91.1 |
| 2048 cathedral VENOM | ours | 52.17 | 65.12 (2.53) | 108/112 | 689 | 2795 | 3 | 3 | 17.3 / 16.3 / 25.6 | 112.8 |
| 2048 cathedral PHANTOM | original | 43.25 | 53.03 (3.99) | 88/112 | 102 | 1625 | 17 | 0 | 3.7 / 19.3 / 52.8 | 84.8 |
| 2048 cathedral PHANTOM | ours | 40.95 | 53.21 (1.50) | 100/112 | 487 | 2623 | 2 | 1 | 30.7 / 23.2 / 23.9 | 117.4 |
| Pure Blue Ridge VENOM | original | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Pure Blue Ridge VENOM | ours | 38.32 | 44.03 (0.23) | 109/112 | 235 | 3960 | 3 | 0 | 7.5 / 16.2 / 27.4 | 60.0 |
| Pure Blue Ridge PHANTOM | ours | 33.15 | 38.55 (0.29) | 94/112 | 130 | 8018 | 18 | 0 | 3.2 / 40.8 / 18.1 | 71.7 |
| Pure Sebenco VENOM | ours | 42.67 | 48.57 (0.38) | 101/112 | 63 | 5843 | 11 | 0 | 2.1 / 23.9 / 34.0 | 61.7 |
| Pure Sebenco PHANTOM | ours | 34.32 | 42.03 (0.45) | 99/112 | 80 | 10547 | 13 | 0 | 2.7 / 54.9 / 22.5 | 75.5 |

Finish order is printed per seed on each `ROW` (slots in finish order); across
seeds it is a roster effect, not a driver one, so it is not tabulated.

**Floor.** `FLOOR` rows fly one seed (1) over `perturb::GATE` (five
gravity perturbations of 1e-6 to 1e-3), per driver. Spread of the mean lap over
those five runs: Pulse 01 VENOM original 0.18 s, ours 0.41 s; 2048 cathedral
VENOM original 10.4 s, ours 4.4 s. The seed-to-seed `sd` is the better yardstick
and is in the table: 0.23-0.45 s for ours on Pulse and Pure, 0.71-3.78 s for the
original, 1.5-4.8 s on 2048. A gap is called real when it exceeds twice its
standard error (`se = sqrt(sd_a^2/16 + sd_b^2/16)`). Wall and craft ticks swing
by multiples under the same perturbation (Pulse 01 VENOM ours wall 19-129,
craft 841-2443), so a contact column is only readable as a 16-seed mean and then
only for gaps of that size.

**What the board says** (mean lap, original minus ours, parked player; the same
sweep with the player off, `OAG_NO_PLAYER=1`, so the rubber band reads the pack
instead of a parked craft, keeps every sign and moves a gap by at most 2.0 s:
Pulse 01 VENOM/PHANTOM 4.31/4.58 s, 05 6.97/6.21, 13 6.89/2.11, 16 4.52/4.68;
2048 VENOM/PHANTOM 2.99/-1.17):
- Pulse: the original driver's laps are **4.0 to 6.4 s slower** than ours on 7 of 8 cells
  (se 0.2 to 0.95); 13 PHANTOM is 1.4 s (se 0.73, not distinguishable). Best laps:
  0.2 s faster (13 PHANTOM) to 4.3 s slower.
- 2048 cathedral: VENOM original 5.0 s slower (se 1.35); PHANTOM a tie (-0.18 s, se 1.07).
- Craft contact: ours touches other craft 1.4 to 3.8 times as many ticks as the original on all 10 cells.
  Wall contact: ours 3.1 to 6.4 times on Pulse 01, 16 and 13 VENOM and 4.6 to 4.8 times on 2048; a tie
  on 05 (0.96, 1.04), 1.3 on 13 PHANTOM.
- Respawns: the original respawns far more on `13_Track` (129 and 112 against 2 and 0) and
  `05_Track` (33, 22 against 11, 20); it is wrecked more on the 2048 cathedral (16, 17 against 3, 2).
- Shield: the original loses more to weapons on all 10 cells (1.0 to 2.9 times); ours
  loses more to walls on 6 of 10 (Pulse 01, 16, both 2048); the end pool is lower for the original
  on the 4 Pulse VENOM cells and higher on the other 6.

**The Eliminator** (`16_Track`, VENOM, kill target 5, player parked, 16 seeds,
every seed finished for both). Event time: original min 68.6 / median 103.2 /
max 184.8 s; ours 31.8 / 104.2 / 157.9 s. Per race, mean: deaths 13.8 against
15.0, wall ticks 26 against 187, craft ticks 3826 against 6724, shield lost
walls 0.8 / craft 30.7 / weapon 244.2 against 4.7 / 26.4 / 253.8 per opponent.
The only original timing known is the game's own 85 s on this circuit (one
observation, single run); both drivers' medians sit 18 s above it and the
original driver's min of 68.6 s is below it. This replaces the 139 s median
quoted above for ours.

**Not measured, and why.**
- **Pure's original driver**: `use_original_ai` refuses it (no original tables
  for Pure), so the Pure rows are ours alone, and the board prints
  `original UNAVAILABLE` rather than flying ours twice.
- Pulse 01/05/13/16 at two classes only (VENOM, PHANTOM) and one difficulty;
  the original's level read from `Difficulty::default()`.
- Omega: the 2048 circuit's original driver flies (`original=true`);
  `recommit_board` already lists Omega's `park` and `subway`, but they are not on
  this board. **2048/Omega check: not run for this board**; the harness is the same
  code path (`use_original_ai` on the Omega source), a run is `cathedral_2048_*` with
  an Omega `Cell`.
- Nothing here is compared with the running original: the lap-time gap between
  drivers is a gap between two reimplementations of the behaviour we recovered,
  and the original's lap times are not documented (see "Evidence" above).

## Corner speed: the curvature span, and Outpost 7 (2026-09-06)

`Tuning::curvature_span = 11` caps the span `corner_target` measures a corner over, beside the
yaw-rate limit `v <= max_turn_rate / k`. Both are chosen; this is why, measured on a lone Ace
(`pulse-psp-usa`, 18,000 ticks a circuit) and the two field ground-truth fixtures.

**The cause on `07_Track`** (34-35 shield a lap to the wall, confidence 90 on the collision and
line reading): the line's local curvature peaks at 0.047 (radius 21) at index 2,119, so the hull's
ceiling of about 1.55 rad/s (`100 * 1.68 / 108`; the original measures 1.42-1.51) admits 33
units/s where the craft arrived at 94. The long span read 0.0155-0.0186 there. Ruled out by
measurement: the line (floor under every sample, walls where the track file says), slip and
grip (-8.4 degrees, grounded on every tick), `lateral_accel` (260 to 90 moved the loss 24.08 to
24.11), and the wall response: `wall::resolve`'s tangential bleed is exactly the recovered
`0.035`, and in a held-heading graze 73 % of the cost is the bounce `-(1 + e) v_n / D` and 27 %
the friction (`crates/physics/src/wall/tests.rs`). **Do not retune the wall response.** The
hull-contact caps never bound on 24,000 ticks, and `FUN_0883e64c` is `Ship_State` (84), so
opponents do take contact damage.

**The sweep** (`crates/raceplay/tests/ai_span_sweep.rs`, `OAG_SWEEP_SPAN`; yaw limit on, except
the first row). `13 end` is the shield left on `13_Track`; `untimed` must be 0; field floors are
mean 0.70 and worst 0.45.

| span | solo shield total | respawns | clean circuits | `13` end | untimed | field mean | field worst |
| --- | --- | --- | --- | --- | --- | --- | --- |
| no yaw limit, uncapped | 562.04 | 1 | 12 | 2.90 | - | - | - |
| 4 | 689.31 | 3 | 11 | 13.91 | - | - | - |
| 5 | 738.77 | 1 | 12 | 14.82 | 0 | 0.90 | 0.63 |
| 6 | 726.01 | 1 | 12 | 13.41 | 0 | 0.78 | 0.29 |
| 7 | 715.32 | 1 | 12 | 9.18 | 0 | 0.78 | 0.25 |
| 8 | 709.29 | 7 | 11 | 9.89 | 1 | 0.91 | 0.78 |
| 9 | 709.51 | 1 | 12 | 7.89 | 0 | 0.83 | 0.35 |
| 10 | 725.91 | 1 | 12 | 8.08 | 1 | 0.84 | 0.41 |
| 11 | 705.68 | 1 | 12 | 6.52 | 0 | 0.88 | 0.64 |
| 12 | 704.18 | 1 | 12 | 5.34 | 0 | 0.90 | 0.63 |
| 13 | 675.59 | 1 | 12 | 7.31 | 1 | 0.91 | 0.81 |
| 14 | 688.94 | 1 | 12 | 4.36 | 0 | 0.83 | 0.45 |
| 15 | 683.72 | 1 | 12 | 4.28 | 0 | 0.87 | 0.69 |
| 16 | 669.70 | 1 | 12 | 7.97 | 0 | 0.84 | 0.57 |
| 18 | 649.39 | 1 | 12 | 4.17 | 0 | 0.93 | 0.78 |
| 20 | 660.42 | 1 | 12 | 6.16 | 0 | 0.88 | 0.77 |
| 25 | 620.39 | 1 | 12 | 3.13 | 0 | 0.86 | 0.76 |
| 32 | 620.28 | 1 | 12 | 2.16 | - | - | - |
| uncapped | 613.52 | 1 | 12 | 2.90 | 0 | 0.83 | 0.50 |

11 is a tie-break over 12 inside the band from 7 to 15, not a resolved value: 10 and 13 fail the
field gate because one craft happened to wedge. **A span chosen on the solo board alone turns
field tests red**, so judge an AI tuning change with `test-data`, not `just`.

With span 11 and the yaw limit, `07_Track` went from 33.46/35.11 shield a lap and destroyed on lap 3
to 28.19, 29.08 and 29.69, reaching lap 4.

**What span 11 leaves**: `07`'s two remaining crashes (indices 2,158 and 2,395, arriving with 59.78
and 74.76 units/s into the wall) are the same mechanism: the windowed curvature understates the
true apex by 1.66x (0.01387 against 0.02305) and 1.85x (0.01273 against 0.02359). The craft is at
full thrust into both, so `pace::trail`'s corner-entry gate has no overspeed to correct.
