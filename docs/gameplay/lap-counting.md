# Lap counting

**Status:** implemented, and since 2026-09-16 **a recovery rather than a
convention** for the two things that matter: the loop's shape (confidence 88,
the original's own traversal) and *where the lap begins* (confidence 88, the
original's own rule, read from `RaceManager_Construct`). What is still ours is
recorded under "Where we differ" at the end.

## The problem, as it stood

Until 2026-09-16 nothing in the original had been found that said where a lap
starts or how one is counted:

- **`gate` has no runtime class registration.** `.vex` class `0x3ca` is decoded by
  nothing: all 46 callers of the class registrar were enumerated and none passes
  it, so nothing reads a `gate` payload. See
  [track data](../formats/track.md#where-is-lap-counting). Still true - the
  counter does not use it.
- **No lap or split logic was found in the executable.** Every `lap`-matching
  string is a HUD label, a save key or a music cue. True, and the way in was the
  HUD label: the `Lap` widget's string is written from a field, and that
  field's writer is the counter
  ([race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md)).
- **`Start Position` is a grid slot, not a start line.** One node per track on all
  40 PSP files, 3.3 and 20.5 units off the spline's own centreline. Still true -
  and the line is *derived* from it, below.

## The shape of the loop is recovered

`Course::from_track` (`crates/race/src/course.rs`) walks the track's junction
graph the way the original walks it - confidence **88**,
[track data](../formats/track.md):

```c
Path *next = path->exit->next_primary;
if (path->exit->next_alternate && index(next) == excluded_path)
    next = path->exit->next_alternate;   // branch selection
```

So the ring follows `next_primary` and nothing else. Alternate paths are
shortcuts, chosen by an `excluded_path` argument the caller threads down, and
they are deliberately **off** the ring. On `05_Track` - the one shipped circuit
with a genuine split - the two branches share both endpoints, so a ship taking
the shortcut still projects onto the ring at a sensible distance.

Two details that are ours rather than the file's:

- **The longest closing chain wins**, not the first one found. A malformed graph
  can contain a short cycle that closes perfectly well while covering a tenth of
  the circuit, and taking the first hit would race on it.
- **A chain that never closes yields no course at all.** `Course::from_track`
  returns `None`, the load report says so, and the HUD omits the lap widget
  rather than showing `1 of 3` on a track that cannot count. A best-effort ring
  would produce plausible, wrong numbers.

## Where the lap begins: 154 units past the slot, along the tangent

The original's race manager computes the line once, at construction
(`RaceManager_Construct`, `0x08829124`,
[race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md)):

1. locate the authored `Start Position` on the spline (`AiTrack_LocatePosition`,
   search radius 10,000);
2. step **154.0 units** (`0x431a0000`) from that sample along the sample's
   tangent, in a straight line;
3. locate that point on the spline (radius 100) and keep its arc position.

`Course::from_track` does the same with the ring it builds: nearest ring point
to the slot, `Course::START_LINE_ADVANCE` along that point's tangent, nearest
ring point again - `course.start_index`. The literal is the title's, applied in
the one place that can apply it; it is the same on every circuit, which is why
the constant it replaces happened to work on two.

**The constant it replaces.** Before this, arc-length zero was
`Course::START_LINE_OFFSET = 137.9`, measured *along the ring* from the slot on
one capture of Talon's Junction and observed to count laps in the right place on
Moa Therma. That number was real, but it was a different quantity: it is where
the original **spawns the craft** relative to the slot, not where the line is
(`the_authored_slot_matches_the_captured_start`,
`crates/game/tests/race_ground_truth.rs`, still holds). With the recovered rule
the captured craft starts **16.5 units behind the line** on Talon's Junction
(`the_captured_run_begins_just_behind_our_start_line`,
`crates/trace/tests/lap_capture_ground_truth.rs`) - the original puts its craft
short of the line and lets the first crossing start the race. Our own spawn is
on the slot, further back still, and the same gate below absorbs both.

The path-boundary lead recorded on this page in its earlier form (checked on
all 40 files, 2026-08-30, median 648 units from the line) stays dead; the
recovered rule confirms the line is computed, not authored as a path split.

## How the original counts

`Craft_UpdateLapProgress` (`0x08842a18`), per craft per tick:

- The craft's spline sample carries `t`, the **authored normalised arc
  position** (`SplinePt+0x40`, `0..1` round the circuit - the field
  [track.md](../formats/track.md) had as unknown), and the track object's first
  word is the load-time units-per-`t`, so `arc = t * L`.
- Progress is `arc` **unwrapped** across the circuit: an integer wrap count is
  kept, and each tick the wrap that moves progress least (`0`, `+L`, `-L`) is
  chosen.
- A **crossing count** is `wraps + (line < arc)`. It rises by one at each
  forward crossing of the line and falls by one at each reverse crossing; a
  lap is the count rising by exactly one when it equals the count the next lap
  is expected on.
- The **first** forward crossing sets a `started` flag and records no lap; the
  counter the HUD shows is `next_expected - 1`, initialised so the grid reads
  "Lap 1".
- On a lap: the time is interpolated to the fraction of the tick in which the
  crossing happened, stored in centiseconds in a 20-entry array, compared with
  the best, checked against the profile's records, flagged perfect if no wall
  was hit that lap, and the twenty fastest laps are kept.

## A craft that lands on another road

A craft's place is looked for near its last place and let go only past four times the widest
half-width of the ring (`Course::REACQUIRE_HALF_WIDTHS`): 80 to 281 units on the circuits below.
Where a circuit runs over itself the roads are 15 to 120 apart, so a craft that fell to the road
below stayed placed on the road above, some of the time for the rest of the race. Its driver,
which searches 48 samples round its own index, stood still under the road it thought it was on,
and a reset put it back up there.

**The rule** (2026-12-28, `crates/raceplay/src/landed.rs`), asked on the tick a craft touches
down and of a craft on the ground every 15th tick, a different tick for each slot: when it is

1. more than 12 units over or under the road it is tracked on, along that road's own up, and
2. within 12 units of the surface of the nearest road of the whole track, and inside its edges,

its place becomes that road, its driver is seated there, and the crumbs a reset takes it back to
start again from where it landed. Otherwise nothing is touched. No state is added: whether the
craft was in the air is read at the start of the same tick. The whole track is searched only for
a craft that passes 1. A craft is not asked while its reset cooldown runs: on the tick it is put
back its place is still where it was taken from.

Both moments are needed. A craft may touch a barrier or a slope first and slide onto the road
without leaving the ground again, which only the repeated look sees. The repeated look alone
comes up to a quarter of a second late, and by then some craft have left the road they fell on:
of the 48 falls below it missed one that the touchdown catches and placed another 8.3 s late.

**This is a choice, not the original's.** `AiTrack_LocatePosition` seeds from the last frame's
point on the same path and looks again only past 100 units, whatever the craft touches
([track.md](../formats/track.md), "Locating a ship on the track", confidence 90), though it does
weigh its nearest three paths. A craft falling between two stretches of one path has not been
tried on a running original. 12 and 15 are chosen too: a craft hovers about
6 over its road, a grounded one is nearly always within 8 of it, and crossing roads start at 15
apart.

Craft dropped from the upper road, or thrown 50 units aside and 28 up, that landed on another
road, Phantom, seed 1. "Right" is a place within 40 units of the true one:

| Circuit | Landed on another road | Right within 1 s, before | On the touchdown tick, after |
| --- | ---: | ---: | ---: |
| Our own two-level circuit, 80 throws | 10 | 2 | 10 |
| 2048 `bridge`, 20 drops | 18 | 2 | 18 |
| Pulse `06_Track` reversed, 20 drops | 10 | 0 | 10 |
| Pulse `06_Track`, 20 drops | 4 | 0 | 3 |
| HD Sol 2, 20 drops | 6 | 4 | 3 |

The rule moved 43 of the 48. Four on Sol 2 are on no road and `Reset` within half a second (one
of them is "right" above only because its old place is that near); the one left on `06_Track`
comes to rest 20 units off any road. In none of the 48 did a craft touch something else first
and then slide onto the road: that case is a test's, not a measured fall. The throws on the disc
circuits never landed on another road: a cage or a `Reset` volume caught them. Our own circuit is a track file that is not in this
repository. The ten that fell there drive on at speed, and a reset half a second later puts each
back where it landed.

**No ordinary race changes.** Single races of 9,000 ticks with eight craft, Phantom, on the 98
circuits of Pulse, HD, 2048 and Pure that load: the rule moved no craft, and searched the whole
track 766 times in all, 125 in the worst race (`bridge`). Its cost is about 2,200 instructions a
tick on `07_Track`, 0.2 %, and 6,300 on 2048's `sol`, 0.6 %.

**2048 and Omega: ported.** Every title runs the one rule, and `bridge` is at the same layout in
both (12,614 units, the same 13 crossings of 40 units or more); each has its own test.

What it does not see:

- a road less than about 18 below, since a craft hovering over it is within 12 of the one above
  (Pulse `07_Track` has a crossing of 15 to 16);
- a road beside at the same height, left alone on purpose;
- a craft that lies more than 12 off every road, as the one on `06_Track` does.

**What it does to a lap.** The lap rules below are not changed by it and read the move as they
read any other:

- to an earlier stretch, progress falls back and that part of the lap is driven again;
- to a later one by more than half a lap, it is a step backwards over the line: `reversed` goes
  up, the craft is a lap down in the order at once, and the next crossing only pays it back. The
  craft drives the rest of the lap and one more for it. On our own circuit, 7,841 round, a fall
  from 8 to 4454 makes that lap 11,228 long instead of 7,833. The lap clock runs on, so no short
  time comes of it;
- to a later one by less than half a lap, progress jumps ahead, and the lap can count at the next
  crossing with that ground not driven, with its time. This is open.

A rule for the short skip leaves the long one a question of its own. If a lap with a skip did
not count, both would cost about the same. If it counted without setting a best time, the long
one could be treated alike, since both lap counters can already be moved forward by less than a
lap (`Standing::jumped`, `RaceState::jumped`), but position alone does not tell a fall far ahead
from one a little back over the line, which would then earn nearly a whole lap: it would need a
top limit.

Tests: `crates/raceplay/src/tests/landed.rs`.

## A lap is a wrap, gated

Progress is the distance along the ring from that zero. A lap is a **wrap** of
that distance - a drop of more than half the circuit in one tick - not a plane
crossing. At 60 Hz even a Phantom-class craft covers a few units per tick against
a circuit thousands of units round, so the two cases are never close.

A wrap alone is not enough, and `RaceState::lap_gate` is the difference. A lap
requires the near half of the circuit **and then** the far half, in that order,
since the last crossing. Two real failures need it:

1. **The ship spawns behind the line.** It sits on the grid slot, which is
   `START_LINE_OFFSET` upstream, so it crosses the line seconds into the race.
   That is a genuine wrap and is not a lap.
2. **Rocking over the line.** Reversing across and driving forward again
   re-crosses it. Counting that would also restart the lap clock, so a few
   seconds of nudging would record an unbeatable best lap.

Reversing over the line does **not** take the lap count down (changed 2026-10-02). The
original keeps a crossing count that falls on a reverse crossing, but the target it
completes the next lap on - and so the HUD lap - is only ever raised
(`Craft_UpdateLapProgress`, `0x08842a18`, [race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md),
confidence 92, read statically, **not** observed live with a reversed craft). `RaceState` and
`Standing` therefore carry `reversed`, the backward crossings not yet crossed forward again:
a reverse crossing raises it and resets the gate, the forward re-crossing lowers it and earns
nothing, and the lap being driven is counted at its next full crossing. Before this the lap was
lowered and the re-crossing earned nothing, so a craft shoved back over the line ended a lap
short in every mode. Rocking over the line still records no lap, which is the exploit the gate
exists for. The player's Eliminator respawn (`last_on_track`) that lands behind the line is the
same case and is now harmless.

## The lap clock starts at the line

**Never before the release, though.** The original's lap clock reads `0.0`
through the whole start-line countdown and takes its first `dt` on the tick thrust
is released (measured 2026-09-29, four captures - see
[race-modes.md](race-modes.md#the-race-clock-starts-at-the-release)), so a lap's
clock here is floored at `oag_race::COUNTDOWN_TICKS`: `RaceState::lap_ticks`. What
follows is about the *first crossing* on top of that.

Lap 1 is timed from the first crossing, not from the standing start, because our
ship spawns on the slot, further behind the line than the original's own craft.
Timing from the standing start would make lap 1 longer than every other lap by
the offset.

**This is every craft's rule, not the player's, as of 2026-08-17.**
`oag_race::Standing` carries a clock and a best lap of its own, so the whole grid
is timed. On a grid the argument above is stronger than it is for one ship: each
slot is a *different* distance behind the line, so timing from the standing start
would give every craft its own error and the field's first laps would not be
comparable even with each other. Slot 0 therefore holds two clocks - its
`Standing`'s and `RaceState`'s - and
`standing::tests::the_standings_clock_agrees_with_the_players` is what stops them
drifting apart.

**Do not compare tick counts against the original's own clock.** Two laps of
3,069 and 3,087 ticks were timed by the game at `0.50.25` and `1.11.08`: the
original accumulates its variable `dt` and interpolates the crossing within the
tick, so its lap times are not frame counts. The lap *counter* is unaffected
and is what to compare. See `crates/hud/src/lib.rs`'s `TICKS_PER_SECOND`.

## Where we differ

Read [race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md)
for the original in full; the divergences that remain are these, each a choice:

- **Progress.** Ours is a ring-point table with a windowed locator; the
  original's is the spline `t` field times a load-time length. Same quantity,
  different instrument; a lap is a wrap in ours and an integer crossing count
  in theirs, and neither lowers the lap on a reversal.
- **Lap 1's clock.** The original does **not** restart its clock at the first
  crossing: lap 1 runs from the thrust release, which is when the race update
  starts stepping crafts and the lap clock leaves `0.0` (measured, see above).
  Ours starts at the line, because our spawn is on the slot rather than the
  original's 16.5 units short of the line, and a slot-timed lap 1 would be
  wrong by a different amount per grid slot.
- **Sub-tick times.** The original interpolates the crossing within the tick -
  and, as read, adds that fraction to a clock that already holds the whole tick,
  so every recorded lap is one frame long. Ours is whole ticks at 60 Hz. Neither
  is implemented as the other; the doc comment on `oag_race::Standing` says so.
- **Progress on the far side of a fork.** The original locates a craft on
  whichever path it is on (`Craft_UpdateLapProgress` passes the AI's excluded
  path, `0x08842af4`) and reads that point's authored progress. Ours is a ring,
  so a craft on a route (`oag_race::course::Route`) is located on the route and
  read at the same fraction of the ring span the route stands in for
  (`Course::locate_on_route`). **Chosen, not measured**: continuous at both ends,
  and on nested routes (2048's `square`) a shared stretch can step back by up to
  40 units where two routes diverge - a lap is 7,890 there and the gate needs
  half of one. Before this a craft on a detour that strayed past the reacquire
  distance could read a lap away (`park`: 4,388 units). See
  `crates/raceplay/tests/branch_progress_ground_truth.rs`.

  2026-12-24: only the route samples that stand in for the ring within twice the
  tracking window of the craft's last place are searched (`Course::locate`).
  Twice, because a route's place on the ring is read by its share of the way:
  2048's `mall` steps 103 units where a route rejoins, and one window cut that
  short for a tick.
  Until then any sample of a route could take a craft anywhere along that
  route's stretch, so on a circuit whose route passes over or beside the ring
  out of turn a craft on the ring was read off the wrong end of the route:
  `Zone_3` (its route is a whole lap) and 2048's `arena`, both in places the
  racing line does not reach. A fix on a route is lost past the same
  distance as one on the ring, as after a respawn, and the global search that
  follows compares the routes too and takes the nearer.

  2026-12-25: the search measures only the points that can be nearest. A point
  cannot be nearer than an earlier one by more than the way along the road
  between them, so a far one rules out the stretch after it, on the ring's
  window (bounded by the distance to the hint) and on the routes (bounded by
  what the ring found); a route's samples also carry their ring points from the
  load instead of a walk round the ring from the fork. The place found is the
  same to the bit, ties included
  (`course::tests::a_craft_is_found_where_looking_at_every_point_finds_it`).
  Before, each craft tested every sample of every route against the window on
  every tick, wherever it was. Instructions a tick, `hash` of `ports/n3ds/check`
  under `perf stat -e cpu_core/instructions/u`, ticks 600 to 3,600 of a Single
  Race (VENOM, eight craft, weapons on, `autopilot`), run to run within 0.02 %:

  | Circuit | Before | After |
  | --- | ---: | ---: |
  | `02_Track` | 433,100 | 406,500 |
  | `03_Track` | 424,800 | 398,400 |
  | `05_Track` (fork) | 1,198,400 | 419,700 |
  | `07_Track` (fork) | 1,125,200 | 403,300 |
  | `14_Track` (fork) | 1,053,500 | 405,300 |
- **The split table, the perfect-lap flag, the twenty fastest laps** and the
  profile statistics the original updates on a crossing are not modelled.

## See also

- [race modes](race-modes.md) - what each mode does with a lap
- [track data](../formats/track.md) - the spline graph and the open questions
- `crates/race/src/course.rs`, `crates/race/src/state.rs`
