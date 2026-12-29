# Collision that moves

No original moves a collider (below), so this is the engine's own. A world can hold parts that
move: a lift, a gate, a sliding wall. The queries answer for them, and `oag_physics::step` carries,
pushes and catches a craft with them. A track file says what moves
([track-file.md](../formats/track-file.md#moving-collision)), and a race moves it
([below](#in-a-race)).

## What the originals ship

Collision that stands still, on every title:

- 2048 and Omega: one triangle list per circuit in world space, with no transform, node or
  animation field, in all 38 files of each ([2048-collision.md](../formats/2048-collision.md)).
- Pulse: every collision node sits at the root with an identity transform
  ([collision.md](../formats/collision.md)).
- HD and Fury, 2048 with both packs, and Omega: of the 221 collision nodes in the 169 `track*.vex`
  files under their `environments` directories, none hangs under an `Anim Transform` (`0x3c0`).
  Read 2026-12-28 with `oag-view --nodes`, walking each collision node's parents to the root.
  Confidence 95.

## The two halves of a world

`oag_physics::CollisionWorld` is a still half behind an `Arc` and an optional moving half behind
another. A race holds the world by value, so a query takes one pointer step to the triangles.
A snapshot copies two pointers. Moving the parts replaces the moving half alone, so a snapshot
keeps the places it was taken with.

A part keeps its triangles and their tree in its own space, and the ray is taken into that space:
nothing is rebuilt when a part moves. Its colliders are numbered after the still ones, and a tie
goes where the title's order says (`Tie`), so the order of hits is fixed.

## Where a part stands

`Path::place` is a function of the ticks since the part's start, and nothing else. A replay, a
rewind and another machine therefore get the same place from the same tick.

- Positions blend linearly. Turns blend component by component, the short way round, and are
  brought back to length one: `sqrt` and arithmetic, no trigonometry.
- An animation's length is rounded to whole ticks and a repeat wraps in ticks, so every round is the
  first one to the bit. The keys are read at the share of the length, so the last key is reached.
- A part's speed at a point is that point's way since the last tick
  (`Raycaster::motion`).

## Over a floor

Everything from here on is chosen, not measured: no original has it.

- **The forces see the craft as the floor does.** While a moving floor is the first thing under the
  craft's centre, within the hover's reach, the floor's speed is taken off the craft's before the
  forces are evaluated and put back after. The hover spring damps the speed the two close at, and
  grip, drag and brakes hold the craft to the floor.
- **A floor that changes speed hands the change on.** A craft that was hovering when the floor
  starts, stops or turns round gets the same change in the same tick, and is moved along by one
  tick of it, so it keeps its place on the floor. In the tests no tick changes a craft's speed by
  more than the floor's own change plus what gravity and the spring do on a still floor.
- **A floor lifts and never pulls down.** Along the floor's normal the craft takes a change only
  upwards, and only up to the floor's own speed. A lift that stops lets go of the craft: from
  30 units a second the test craft hops about 10 units, from 120 it flies over 120. A floor that
  drops faster than the craft falls leaves it in the air.
- **A craft that drives on is not snatched along.** Grip brings it to the floor's speed: a floor
  crossing at 20 units a second has it within two seconds, one running the craft's own way,
  where only drag works, in about eight.
- **A turning floor turns the craft with it.**

A part made with `Part::carrying(false)` does all of this along its normal alone: it lifts a craft
and slides away under it.

## Against a wall

The contact law of a still wall finds a surface between the hull's centre and its box points, no
deeper than two units ([contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md) has Pulse's). A wall that moves can be
past the centre in a tick, and a craft that stands still is never swept. So before the contacts are
taken:

1. Each box point's way over the tick is followed in the part's own space, from where the craft's
   centre stood a tick ago to where the point is now. Whatever the two speeds are, a face between
   them has come through that point.
2. The hull is set back along that face's normal until half a unit overlaps.
3. The title's own contact law resolves the overlap, with the part's speed at the contact point
   taken off the craft's. The push, the shield it costs, the friction and the sparks therefore
   follow the speed the two close at, by each title's own rules.

A moving floor gives no bounce (`Laws::floor_restitution` is zero for it), so it throws nothing
faster than it goes itself.

A wall coming on at 30, 60 or 120 units a second costs the test craft 1, 2 or 4 of 100 shield as it
hits, then takes the craft along. While it pushes a craft sideways against its grip it goes on
costing shield, 4 to 5 a second at 60.

`moving_parts_ground_truth` drives a wall at 120 units a second into every craft of a field in every
class of Pulse, Pure, HD, 2048 and Omega: eight angles of the craft, four slants of the wall, the
craft standing, fleeing and driving at it at 60 and 250. No box point ends a tick more than 0.6
units behind the wall. The unit test does the same for each contact law the titles differ by.

## Caught

After the contacts, a hull with a part within two units is pushed out of whatever it is deepest in,
the part or what stands still, up to 16 times. That finds the corner that has room for it, and it
takes back what the contact law overshoots: that law pushes once for every box point, which on a
craft held between a lift and a ceiling adds up to more than the hull's height.

If more than half a unit of the hull still sits in the part, there is no room, and
`WallResponse::caught` says so in that same tick. The craft is then on the open side of what stands
still, and the part will go on through it, so the race has to take the craft away at once. Nothing
counts ticks, so a snapshot carries nothing for it.

A wall that shuts on a wall, a lift under a ceiling, a gate from above and two closing doors are
each caught at every speed tried from 1 to 120, with the craft still between the two. A gate that
leaves room, and a wall that pushes a craft along a slanted one, catch nothing.

## In a race

`crates/raceplay/src/movers.rs`, since 2026-12-28. Everything here is chosen.

**Where things stand.** At the start of tick T everything is moved to its place at the end of that
tick, so the craft are stepped against it, and between two ticks it stands at the race's tick. The
only state is the tick each triggered animation started at. A trigger is heard at the end of the
tick a craft enters it, and the animation is one tick in at the end of the next. While it runs it
hears nothing more.

**What travels.** The starts, and which triggers each craft is inside, are in the snapshot, in
`RaceSim::state_hash` and in the state a server sends a room of mixed titles; a race that takes
such a state puts everything in its place again. `oag_net::weapon_sync::digest` has the starts too,
because a gate somebody else opened moves no craft for a while and the client would otherwise not
correct itself. The circuit's fingerprint has each part's shape, path and start, not its place, and
the rules' fingerprint has `trapped`. A circuit where nothing moves adds nothing to any of them, so
its hashes and its fingerprint are what they were.

**Sent back.** An animation with an `oag_off` turns round wherever it is
([track-file.md](../formats/track-file.md#moving-collision)). Its state is then a `Run`
(`oag_physics::collide::moving::Run`): the tick of the last order, how far into the animation it was,
which way it goes, and which way it went in the tick before the order. Those four say where the part
is, was a tick ago and was two ticks ago, which is what its speed and the change of its speed are
taken from; no walk through the ticks is needed. Only such an animation adds the last three to the
hash, the digest and a server's state, in two words, and only a circuit that has one adds anything to
its fingerprint. In the tick after a turn the change of speed is twice the speed, and a craft on the
part is handed it once.

**By lap and by the clock.** A track's `[[channels.send]]` rows
([track-file.md](../formats/track-file.md#by-lap-and-by-the-clock)) are looked at after the laps of
the tick are counted, and what they send counts as sent in that tick: the orders of the tick are gone
through once more, with the same rule for two at once. Nothing is stored for them. A lap is a craft's
lap before the tick against its lap after it, GO is tick 272 in every race, and a picked value is the
first number of a generator seeded with the race's seed, the row and which send it is. The rows are in
the circuit's fingerprint where there are any. Code: `crates/raceplay/src/movers/sends.rs`, tests
`crates/raceplay/src/tests/sends.rs` and `crates/net/tests/moving_parts.rs`.

**A caught craft** is taken away in the tick it is caught:

| `track.trapped` | What happens |
| --- | --- |
| `put_back` | The reset: up to 5 shield for a person, and back onto the oldest crumb |
| `destroyed` | A wreck by the mode's own rules, nobody credited |
| `destroyed`, for an opponent while half the field or more is wrecked | Put back |
| either, in a Time Trial or a Speed Lap | Put back. The run goes on and the lap counts |

A person always gets what the author wrote, on every machine of a network race and in every half of a
split screen: the rule asks who flies the craft (`Controller`), not at which machine.

**Gives way.** A gate with an `oag_off` that stands shut for good, so that only an order would open
it, opens by itself for a craft that has waited 15 seconds, or as long as its `oag_gives_way` says;
0 is never. It plays to whichever end is open. Code: `crates/raceplay/src/movers/give_way.rs`.

- An opponent waits while it stands still at the gate. A person waits while the craft is racing
  within 120 units of the gate and before it, at rest or not, so a Time Trial with nobody else on the
  road is never closed for good.
- An order in the same tick comes first. An author who sends the shutting order in every tick keeps
  the gate shut, and the rescue after 20 seconds is what is left
  ([ai.md](../gameplay/ai.md#at-a-gate-that-is-shut)).
- The wait is counted in `stalled_ticks`, which was in the snapshot and in the hash before. A
  server's state for a room of mixed titles does not carry it, as for the rescue: a machine that
  joins there counts from what it has, and takes the opening from the server's next state.

**Fair warning.** A craft that sees the gate start to shut has to be able to stop, or to be through.
At `v` units a second, braking at 45 units a second squared to a stop 22 units short, that takes
`v / 90 + 22 / v` seconds. A field of eight in PHANTOM with weapons and pads, 90 seconds on every
circuit of each title (2026-12-29), speeds over all craft and ticks:

| Title | Median | 99 % | 99.9 % | Fastest |
| --- | --- | --- | --- | --- |
| Pulse (PSP) | 177 | 252 | 273 | 364 |
| Pure | 120 | 255 | 281 | 316 |
| HD/Fury | 187 | 250 | 267 | 376 |
| 2048 | 187 | 266 | 297 | 428 |
| Omega | 196 | 251 | 277 | 459 |

3 seconds are enough up to 262 units a second, 3.5 up to 308. The loader therefore warns below
**3.5 seconds**. What is faster than that is a moment after a Turbo or a fall.

**Put back where nothing moves.** A crumb is laid only where no part ever gets to, with 12 units to
spare, and a respawn onto the line goes to a crumb instead if its place is in some part's way. The first
crumb is the grid slot: where a part crosses that, the craft goes further back along the line.

**Over a moving floor** the distance reset and the rescue from beneath the line wait: a craft on a
lift is far from its line and not lost.

**The picture** takes its clock from the simulation (`Cue::Mover`): at a draw between two ticks it is
between the two places, turned by the same blend, and it stands still while the race's tick does,
through the flyby too.

**Opponents**: [ai.md](../gameplay/ai.md#at-a-gate-that-is-shut).

What pins it, all without a disc: `oag-raceplay`'s `tests::movers` (the same hash straight through,
after a rewind, after a server's state and in a replay; caught in both ways and against the clock;
crumbs; the picture; all of the first over a turn in mid-movement) and `tests::gives_way` (who waits
and for how long, the same tick after a rewind and after a server's state, half a field), and
`oag-net`'s `moving_parts` (two people over a link with 40 ms and 10 % loss, every confirmed tick
equal, with a gate that turns round and one that gives way too).

## The feature

The moving half and its check are behind `oag-physics`'s `moving-parts`, which `oag-raceplay`
passes on. The game and the server turn it on, because they open track files. A console build
leaves it off, and its queries ask nothing.

## What it costs a race with parts

An animation that moves collision is at most **120 seconds** long (`oag_trackfile::moving::LONGEST`,
refused on read and on write). A race looks along all of it as it loads: for the box round
everywhere a part gets to, and ten times a second for whether it takes a line's road away. Without a
limit one stray key would hold the load up for good.

Measured 2026-12-28 with `tests::movers::what_a_long_animation_costs` (`OAG_SWEEP=1`, `release`, a
Ryzen workstation with other work on it): the forked oval, eight craft, 64 parts, the first 1,800
ticks. *Gates* are shut for all but two seconds of a round. *Along* are walls that go most of the
way round the ring on the line itself, the worst there is for the load.

| | Load | A tick, mean | One tick in a hundred is over |
| --- | --- | --- | --- |
| No parts | 1 ms | 0.03 ms | 0.03 ms |
| Gates, 10 s | 6 ms | 0.09 ms | 0.19 ms |
| Gates, 60 s | 30 ms | 0.09 ms | 0.25 ms |
| Gates, 120 s | 62 ms | 0.10 ms | 0.25 ms |
| Along, 60 s | 0.90 s | 0.15 ms | 0.44 ms |
| Along, 120 s | 1.76 s | 0.19 ms | 0.48 ms |

A tick does not cost more for a longer animation: each gate keeps the stretches in which it is shut
(`movers/shut.rs`) and finds the next opening among those.

## What it costs a race without parts

Instructions of 900 ticks of an eight-craft race, weapons on, counted by `valgrind
--tool=callgrind` on the `dist` profile (2026-12-28), against the tree before the split:

| | Pulse | HD |
| --- | --- | --- |
| Feature off, `oag_physics::collide` | +0.00 % | +0.00 % |
| Feature off, whole tick | +0.01 % | -0.02 % |
| Feature on, the split alone, `oag_physics` | +0.31 % | -0.28 % |
| Feature on, the split alone, whole tick | +0.11 % | -0.18 % |
| Feature on, with the contacts, `oag_physics` | +0.60 % | +0.08 % |
| Feature on, with the contacts, whole tick | +0.36 % | +0.14 % |

A step asks once whether any part moves (`Raycaster::moves`), and each wall contact asks for its
surface's speed. On Pulse the split's extra instructions are 0.58 % of what `collide` alone costs,
over the 0.5 % aimed for; it was accepted as 0.11 % of a tick. With the feature on the queries are
inlined into their callers differently, so `collide` alone cannot be compared. The `release`
profile cannot answer this at all: its many codegen units move inlining about with every edit, by
several per cent.

On a PSP-3000, with the feature off, on Pulse's `16_Track` with eight craft (2026-12-28), the split
adds 3.1 KB to the program. Four whole races, without it and with it by turns:

| | Work per picture | Pictures a second |
| --- | --- | --- |
| Without | 16.68 and 16.65 ms | 52.8 and 52.9 |
| With | 16.70 and 16.71 ms | 52.8 and 52.8 |

All four have the state hash `e17c746e821c5389` at tick 1800 and end at tick 7583. Less than about
0.3 ms cannot be told apart this way, so the split has no cost that shows.

The race's state hash at every 300th of 5,400 ticks is the same before the split, with the feature
off and with it on, on ten races over Pulse (PSP and PS2), Pure, HD, 2048 and Omega.
`moving_parts_ground_truth` pins that a part out of reach changes no tick of a Pulse or an HD race.
