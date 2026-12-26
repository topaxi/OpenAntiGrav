# Facing back: the wrong-way warning and the wrong-way kill

What tells a craft it is turned round, on which road that is asked, and when the player sees
it. 2026-12-24.

## The question

One dot product, on every title: the craft's forward against the direction of the track where
the craft is, below **-0.4** (about 114 degrees off).

| Reader | Pulse PSP | What it does |
| --- | --- | --- |
| The warning's raw flag | `PlayerStatus_Update` `0x0883b3b8` -> status `+0x8c` (92) | see below |
| The Eliminator's kill | `Ship_UpdateEntity` `0x088418e0`, modes 8 and 18 ([craft-flags.md](../ghidra/functions/psp-pulse-usa/craft-flags.md)) | the engine dies, the airbrakes go full |

Ours is `RaceSim::facing_back`, read by the warning, the kill, the XP tally's speed-pad award,
the race line's marker, the proximity bar's side and the rumble. Until 2026-12-24 the warning
had a threshold of its own, `0.0`, chosen.

## Which road

The track passes over and beside itself, most of all on 2048's own circuits. The nearest
sample of the whole track then belongs, in places, to the other road, and that one often runs
the other way. Ours asked that sample until 2026-12-24, so a craft flying its own way round
was told it was turned.

It is now asked of the road the craft is **tracked** on: `oag_race::Course::travel_direction`,
a search near the craft's last place (`Standing::course_index`), which knows a route off the
ring as well as the ring ([lap counting](lap-counting.md)).

**Census** (`crates/raceplay/tests/wrong_way_ground_truth.rs`): every circuit of every title,
flown sample by sample along the ring and along each route, at the centre line and at 0.8 of
the half-width either side, 4 and 20 units up, always facing the road's own way. The longest
stretch at 100 units a second on which each lookup called the craft turned:

| Circuit | Nearest sample | From | Tracked road |
| --- | ---: | --- | ---: |
| 2048 `bridge` | 11.6 s | `(2628, 32, 184)`, right edge, 20 up | 0 |
| 2048 `park` | 1.1 s | `(1389, 22, -3701)`, right edge, 20 up | 0 |
| 2048 `cathedral` | 0.8 s | `(4171, -10, 108)`, left edge, 20 up | 0 |
| 2048 `arena` | 0.7 s | `(1547, 23, -3952)`, left edge, 20 up | 0 |
| 2048 `tower` | 0.5 s | `(312, 25, 764)`, left edge, 20 up | 0 |
| Pulse `05_Track`, `21_Track` | 4.6 s | `(-399, -2, 876)`, the edge, 20 up | 0 |
| Pure Sebenco Climb, Blue Ridge, Sinucit | 0.6 to 1.0 s | the edge, 20 up | 0 |
| Pure Citta Nuova | 0.3 s | a hairpin's edge | 0.17 s |

**Races.** Whole races, both drivers (ours and Pulse's original), counting the craft that flew
nose first and were further round the lap a second later: 88 single races of 9,000 ticks on
2048's ten and Pulse's twelve circuits, a full field and a lone craft each, and 48 Eliminators
per driver on Pulse's `16_Track`; 8.1 million such craft ticks.

| | Nearest sample | Tracked road |
| --- | ---: | ---: |
| 2048 `bridge`, 4 races | 475 ticks, the longest 125 (2.1 s) | 0 |
| 2048 `cathedral`, 4 races | 120 ticks, the longest 29 | 0 |
| 2048 `arena`, 4 races | 4 ticks | the same 4, in a race where a craft was truly turned for 112 ticks |
| the other 19 circuits, 76 races | 0 | 0 |
| the 96 Eliminators | 0 | 0 |

So on `16_Track`, where the wrong-way kill is armed, neither lookup ever killed a craft that was
flying forwards; the kill was exposed to the fault on `05_Track` and `21_Track` alone, at the
edges of the road.

**What is left.** At the edge of a wide hairpin the nearest point of the centre line is round
the bend, on the craft's own road. The tracked lookup reads Pure's Citta Nuova wrong for four
poses there, inside the half second the warning waits, and a craft really turned round goes
unnoticed for up to 1.7 s there and up to about 1.1 s on Sebenco Climb. The original picks
among the nearest three paths by the road's cross-section
([ai-locate.md](../ghidra/functions/vita-2048-eu-v104/ai-locate.md)); that is not ported.

A track with no closed ring has no tracked place and still asks the nearest sample.

## The warning

`Hud_UpdateWrongWay`, the same on all five titles:

```c
if (raw == shown) held = 0;
else { held += dt; if (held > 0.5) { shown = raw; held = 0; age = 0; } }
age += dt;
lit = shown && ((int)(age * 1.5) & 1);
if (lit) { if (!voice) voice = play("WRONGWAY"); text = "WRONG WAY"; }
else voice = 0;
```

So a turn shorter than half a second shows nothing, the first light comes 0.67 s after the
half second is over, and the cue sounds once per light. The warning goes off half a second
after the craft is put right.

## The five titles

| Title | Function | Confidence | Departs in |
| --- | --- | ---: | --- |
| Pulse PSP | `0x0881b230` | 90 | nothing |
| Pure | `0x0881f1dc` | 85 | nothing |
| HD/Fury | `0x00093c48` | 88 | rumble 17 with each cue; the widget is blank in modes 8 and 20, the Eliminators, where the cue and the rumble still play |
| 2048 | `0x81156bd6` | 88 | a Zone-family race waits **2.0 s** on the way in; its own events post `WrongWay_NGP`, and its own Eliminator posts nothing; a HD or Fury campaign event posts `WRONGWAY` and blanks the widget in an Eliminator |
| Omega | inside the HUD update `0x0126b030`, `0x0126ef47` to `0x0126f38e` | 85 | as 2048 (`0x0186e768`: `0.5`, `2.0`), with HD's rumble 17 |

All read statically, none watched running. The addresses and evidence:
[Pulse and Pure](../ghidra/functions/psp-pulse-usa/hud-wrong-way.md),
[2048 and Omega](../ghidra/functions/vita-2048-eu-v104/hud-wrong-way.md), HD in
[hud-message-triggers.md](../ghidra/functions/ps3-hdfury-eu/hud-message-triggers.md).

The raw flag's `-0.4` is read on Pulse and Pure. HD writes its own from the same dot
(`PlayerStatus_Update` `0x000cb928`) against a vector whose value was not resolved there; its
craft flag `craft+0x6ad8` is `-0.4`, and so is 2048's `pilot+0x6128`.

**2048 against Omega: ported.** Both run the same law off the same numbers, wired as
`oag_title::hud::WrongWayArt::VITA`; each posts `WrongWay_NGP` out of `Weapons_NGP.bnk`.

Ours: `oag_race::wrong_way::Warning`, one per slot, advanced by the race's own tick (so a console
port raises `Cue::WrongWay` too) and never `World` state or hashed; the HUD widget and the rumble
follow the same warning. Only a drawn tick moves it, as before: a replayed tick does not.

## A held pose

A posed capture (`--pose-hold`) runs the clock with its craft free and puts the pose back only
on the frame it writes. A craft at rest slides and turns under the clock, in the original as in
ours ([grid state](../physics/grid-state.md)), so over a tour's thousands of ticks it ends up
facing back, the warning comes up for that craft, and the frame showed WRONG WAY on a pose that
faces along its road. Five tour pictures did (2026-12-26):

| Picture | dot on the pose | dot when the clock ran out | Ticks |
| --- | ---: | ---: | ---: |
| HD Metropia, 67 % | 0.997 | -0.56 | 5729 |
| HD Modesto Heights, 81 % | -0.3998 | -0.74 | 1584 |
| HD Talon's Junction Reverse, 67 % | 0.998 | -0.41 | 6622 |
| Pulse PS2 Platinum Rush White, 17 % | 1.000 | -0.42 | 2048 |

The fifth, Pulse PS2 Tech de Ra Black at 17 %, turned up in a render of all 733 tour places
before and after the fix: those five pictures lost the text, the other 728 are the same pixels,
and all 733 end on the same state hash. The tracked place was right on the four in the table
(the tracked sample is the nearest sample on every sampled tick), so this was not the road
lookup. The held frame now rebuilds the player's
warning as if the craft had stood on the pose since the start
(`Race::rest_wrong_way_on_pose`): a turned pose still shows it, after the delay and the dark
half blink (`crates/game/tests/pose_hold_ground_truth.rs`).

Modesto's pose faces across the road, 113.6 degrees off, 0.0002 inside the threshold. The
original's one frame shows no text there; HD's own raw threshold is not resolved (above) and a
single frame can fall in the dark half of a blink.

**Play does not reach the held pose's fault.** Run on HD (2026-12-26): twelve reversed circuits left 600
ticks on the grid, a craft moved half a lap ahead, and one dropped off the track and put back
never lit the warning facing the road's way; a warning already up went off within 0.7 s of the
put-back.

**A rewind did, at the race's start.** Photo mode's rewind and the replay viewer's jump play up
to 60 drawn ticks into the tick they show, longer than the delay, so the warning follows them.
A target in the first half second has fewer ticks than that behind it, and kept the warning of
wherever it had jumped from. A seek from tick 0 now starts with no warning, and leaving photo
mode puts the live race's warning back (2026-12-26;
`a_rewind_to_the_start_shows_no_warning_from_the_live_race`,
`a_seek_to_the_start_shows_no_warning_from_where_it_stood`).

In a Zone-family race on 2048 and Omega the way in waits 2.0 s, 120 ticks, more than a jump
plays: a jump there can show a turned craft without its warning until play goes on. Switching
off still takes half a second, so no stale text stays. Read from the code, not run.

## Not ported

**Zone hurts a craft that stays turned.** `PlayerStatus_Update` counts the raw flag in Zone and
past 5 s calls `Ship_Damage(dt * 15)`: Pulse mode 6 (`+0x140`), Pure (`0x08928274`), HD for modes
6, 13, 14 and 21 (`+0x158`, its two numbers unread). Ours has no such damage. Confidence 88 on
Pulse.
