# `arena`: the Beneath rescue against a field's own road

2026-12-08, lane `arena-beneath-census`. 2048 and Omega `arena`, seed 1, Single Race, Ace,
seven opponents, the player parked, all four classes, the field on the original driver
(`use_original_ai`, `FireLaw::Original`: a default race). Probe:
`beneath_rescue_table_original_driver` (`crates/raceplay/tests/arena_beneath_ground_truth.rs`,
`OAG_SWEEP=1`, `OAG_FIELD_OURS=1` for our driver). Two runs of each field were identical
(the sim is deterministic). Confidence for the cause below: 90 (24 of 24 rescues, plus the
switch-off run); for "the original has no such rule": 85 (the trigger list is read, not
measured on arena).

## Result

**The craft are on their own road when rescued.** Every one of the 24 rescues under the
original driver (5 on 2048, 19 on Omega) is a craft grounded at y 41.3-41.7 (once 39.6-39.8),
the lower road, 21.2-21.7 units under the line (y 62.9), never airborne between landing at
ring ~4495 and the rescue, and moving at 130-170 u/s. Switching the rescue off
(`OAG_BENEATH_OFF=1`) leaves the same two fields (2048 PHANTOM, Omega VENOM) finishing 7 of 7
with **no respawn of any cause**.

**Cause X is the rescue's corridor test, not the line, the height or the road the craft
steers onto.** The dwell counter needs two things: the craft is more than 15 units under the
line (true for every craft on this stretch, latched or not) and the latch `beneath_wide` is
set. The latch is raised by any grounded tick outside the corridor while the craft is *not*
yet counted under the line, and is never lowered again once it is under (it is only updated
when `!under`). Here that window is the ramp where the line climbs from the road onto the deck
(ring 4516-4554, the samples are `is_unsupported`, so `under` is masked off): the corridor
narrows from +-15.7 to +-12.9 over that stretch while the lower road stays 30 wide, and a craft
that hugs a wall at |lat| 13.4-15.6 reads 0.0-1.2 units outside the narrowing corridor for a
tick. The latch then stays up through 4555-4724 even at lat -3, and 90 ticks later the rescue
fires.

Passes under the deck (ring 4555 reached under the line) and rescues, original driver:

| Title | Class | Passes | Latch up at onset | Rescued |
| --- | --- | --- | --- | --- |
| 2048 | VENOM | 12 | 2 | 2 |
| 2048 | FLASH | 14 | 1 | 1 |
| 2048 | RAPIER | 14 | 1 | 1 |
| 2048 | PHANTOM | 17 | 1 | 1 |
| Omega | VENOM | 19 | 6 | 6 |
| Omega | FLASH | 14 | 5 | 5 |
| Omega | RAPIER | 18 | 4 | 4 |
| Omega | PHANTOM | 17 | 4 | 4 |

Every craft with the latch up is rescued, none without it. Latch rises, all on the ground,
all at the corridor edge (rescue ring is where the craft was put back; rise ring is where the
latch last went up; margin is how far outside the bound):

| Title | Class | Rescues (ring) | Rise ring | `lat` against corridor at the rise | Sample supported |
| --- | --- | --- | --- | --- | --- |
| 2048 | VENOM | 4660, 4665 | 4544, 4541 | 13.7 [-13.8, 13.6]; 14.2 [-14.1, 13.9] | no, no |
| 2048 | FLASH | 4682 | 4526 | 15.4 [-15.2, 15.3] | no |
| 2048 | RAPIER | 4683 | 4554 | 12.9 [-13.0, 12.8] | no |
| 2048 | PHANTOM | 4711 | 4553 | -13.4 [-13.1, 12.8] | no |
| Omega | VENOM | 4665, 4633, 4638, 4660, 4660, 4659 | 4527, 4516, 4549, 4540, 4541, 4541 | 15.2, -15.6, -13.5, -15.0, -15.0, -15.0 against bounds 13.4-15.7 | 5 no, 4516 yes (-15.6 against -15.6) |
| Omega | FLASH | 4703, 4668, 4675, 4670, 4664 | 4542, 4540, 4528, 4541, 4541 | -14.7, 15.1, -15.1, -15.1, 15.0 | no |
| Omega | RAPIER | 4720, 4711, 4672, 4699 | 4542, 4540, 4541, 4540 | -15.0, 15.0, 15.0, -15.0 | no |
| Omega | PHANTOM | 4662, 4724, 4700, 4702 | 4525, 4541, 4542, 4544 | -15.3, 14.2, -14.8, 14.4 | no |

The craft sit at |lat| 15.0 (the lower road's wall) again and again: the original driver
drives the road to its walls here, our driver (Measured) stays inside +-12. Our driver on its
own fire law is rescued the same way: Omega VENOM slot 4 rises on the ground at ring 4541
(lat -14.7 against -14.1), 2048 PHANTOM slot 5 rises **in the air** at ring 4550 (y 58.0, 5 units
under the line, lat -14.2 against -13.3), because the latch also rises in flight.

## The original has no such rule

`Beneath` is ours (`oag_race::recovery::BENEATH_LINE`: "Ours, chosen, not measured against the
original"; `Title::reset_enables` marks it `Sourced::chosen`). The original's four respawn
triggers are the reset volume, four seconds airborne, 200 units from the located sample for
half a second, and the collision cage ([leaving-the-track.md](leaving-the-track.md)); none of
them reads a craft on a road under its line, and none fires on this stretch (the switch-off run
has no respawn at all). The difference is the rule's existence: the original racing its own
field on `arena` would not rescue these craft.

## What a fix has to do, tried and not done

Skipping the latch update on unsupported samples (a ten-line change to
`RaceSim::beneath_too_long`) turns 2048 PHANTOM on the original driver green and leaves three
of the four gated tests red: Omega VENOM still fires twice (a rise at ring 4516 on a
**supported** sample, margin under 0.05; the corridor there is already the deck's), and 2048
PHANTOM on our driver fires at the airborne rise. Not small, so not made.

**2048 and Omega:** the same arena layout and corridor on both (checked: the same rise rings and
bounds 4516-4554 on both), so one fix serves both. Pulse and HD: Pulse's `05_Track` pit rescue was the one
Beneath case measured, and it turned out to be a craft on route 1's deck. Since the fork
re-commit scores height (2026-12-11) that craft is re-committed, not rescued
(`the_pulse_05_track_field_on_the_alternates_deck_is_re_committed_not_rescued`). HD has no
ring line here, not checked.

## Since then (2026-12-25)

The latch now needs a craft more than 2 units outside the corridor (`WIDE_MARGIN`), and a craft
inside the corridor when the rescue is due is put back only if the road under it does not lead
back to the line ([ai.md](ai.md), "The race's beneath rescue asks the same").
