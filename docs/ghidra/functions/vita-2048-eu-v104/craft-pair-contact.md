# 2048's craft against craft: elastic, spun at the point, weighted by immovability (2026-12-26)

How two craft meet in Wipeout 2048 (v1.04). Read off the Thumb-2 listing (the decompile names the wrong NEON scalars) and held to
83 contacts of the running original. It is Omega's law term for term ([that page](../ps4-omega-eu/craft-pair-contact.md)) and
HD's plus the weights ([that page](../ps3-hdfury-eu/craft-pair-contact.md)). Implemented as `oag_physics::pair::respond_by`.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x811d38f6` | `Body_ResolveContactPair` | 94 | the law below, 83 of 83 contacts |
| `0x8118a75a` | `Collision_TestBoxBox` | 85 | box against box: the six face axes with the half-depth bias on the up axes, nine reject-only edge axes, the midpoint of the centres; half extents live `(1.875, 1.3125, 4.875)`, `0.375` of the file's `5 x 3.5 x 13` |
| `0x81191292` | `Broadphase_FindPairs` | 80 | sweep and prune over an active list, table sized `(n * n - n) / 2` (`0x81190e0c`): a pair is listed once; the live contact list held each pair once |

## The law

With `n` from A to B, `P` the contact's point, `d` its depth, `e` the file's `<Collision shipShipCofR>` (`0x8151fc2c`, `1.0`):

```text
vn    = (v_B,p - v_A,p) . n                 v_p = v + omega x r; returns if vn > 0.5
j     = -(1 + e) vn / D                     D: both inverse masses and both lever-arm terms
delta = imm_B - imm_A                       only if either is above 0
|J_A| = |j| * min(1, 1 + 0.8 delta)         |J_B| = |j| * min(1, 1 - 0.8 delta)
v    += J / m, L += 0.1 * R^T (r x J)       at the contact point
x_A  -= (0.25 + 0.2 delta) d n              x_B += (0.25 - 0.2 delta) d n
```

`imm` is the team file's `<Misc immovability>`, copied from `team+0x478` to `owner+0x40` at `0x811cfa82`-`0x811cfaa2`. Live, the
field holds `0.4` and `0.0`: the `0.4` craft takes `0.68` of the impulse the other takes.

## Who pays

The ring walk at `0x811c21b2` charges each craft `0.035 * |J|` (`0x3d0f5c29`, the product at `0x811c22c6`) into
`Pilot_TakeDamage` (`0x811c4a06`), HD's amount on the craft's own impulse. Confidence 84: read, not isolated live (the captured
race has weapons off). The team file's `normal_collision_multiplier` and `zone_collision_multiplier` (`team+0x4ac`, `+0x4b0`) have
no reader in `0x81180000`-`0x811e0000`, the range searched.

## The measurement

`scripts/vita-2048-craft-pair.py` inside `scripts/vita-2048-weapons.py`'s Vita3K, the campaign's first event (Empire Climb, eight
craft, no weapons). The two craft are written into place under a stop signal and both bodies, both rings and the contact list are read
under another as soon as both rings hold an impulse. The state before a contact is the logged one less the ring's impulse and the
push, so the test is whether the law finds the impulse the original recorded.

| Claim | Result | Confidence |
| --- | --- | ---: |
| `j`, `e = 1`, `D`, the point rate | 83 of 83 contacts within `1 % + 0.02`, closing `0.03` to `56` units/s: tail, side both ways, nose on, nose into a side | 94 |
| the immovability weights on the impulse | craft of `0.4` against `0.0` take `37.896` and `55.729`; the law says the same | 95 |
| the weights on the push | on 31 unequal contacts the logged point is the midpoint of the craft's places before the weighted push to `1e-4`; an even push misses it by `0.057` at the median and `0.25` at the most | 92 |

Left out of the 83: steps where a third craft or the track also hit one of the two, and two contacts whose point was up to 10 units
from the craft, made before the scene was written.

`crates/physics/tests/vita_2048_craft_pair.rs` runs six of them through ours.

## A race of eight, Pulse's pair law against this one (2026-12-26)

`crates/raceplay/tests/pair_law_sweep.rs` (`#[ignore]`d, `OAG_SWEEP=1`): Altima and Park at Venom, Tower and Mall at Phantom, twelve nudged starts a circuit, both laws from the
same start, 48 races each. The player's slot is parked, seven craft fly the original driver, weapons are on, and a race ends when every craft is
home or wrecked. Mean and standard deviation over races; the last column is the mean of the paired differences with its standard
error.

| A race | Pulse's law | Own law | Difference |
| --- | ---: | ---: | ---: |
| ticks in contact, all craft | `1725 +- 833` | `681 +- 308` | `-1044 +- 108` |
| touches | `245 +- 100` | `404 +- 168` | `+159 +- 22` |
| throw of a touch, median, units/s | `1.6` | `3.2` | `+1.6 +- 0.1` |
| throw, nine in ten below | `9.9` | `13.9` | `+4.0 +- 0.8` |
| turn, nine in ten below, rad/s | `0.06` | `0.12` | `+0.054 +- 0.004` |
| shield lost to contact, seven craft | `99 +- 42` | `110 +- 40` | `+11 +- 6` |
| the same, worst craft | `25.6` | `29.2` | `+3.7 +- 2.1` |
| finished / wrecked, of 336 | `300` / `36` | `303` / `33` | |
| respawns, all races | `0` | `0` | |
| last craft home, s | `294.1` | `292.1` | `-2.0 +- 4.3` |

Craft spend two fifths of the time against each other in more and shorter touches and are thrown twice as far; the shield difference is within two standard errors and the results do not move. One start says nothing: a single pair of races differs by more than any mean here except the ticks in contact. A lone craft flies
the same state bit for bit under both laws.

### Bridge's finish time

The campaign's Bridge event ("2048 - Event 2-1") and Tower's ("2048 - Event 1"), twenty nudged starts each, both laws from the same start, player
parked. Seconds until the last opponent is home or wrecked:

| Event | Pulse's law | Own law | Difference | Past 300 s |
| --- | ---: | ---: | ---: | ---: |
| Bridge | `303.0 +- 18.6` | `305.0 +- 18.4` | `+2.0 +- 4.6` | `8` / `10` of 20 |
| Tower | `273.0 +- 4.5` | `273.5 +- 3.2` | `+0.4 +- 1.3` | `0` / `0` of 20 |

Every Bridge race past 300 s is one that lost a craft to a wreck; without a wreck the last is home by 291.5 s. The
law moves which starts lose one, not how many. The slowest of the 40 took 342.8 s, so
`the_field_finishes_bridge` allows 360 s.

## Omega

**Ported, the other way about**: the law was read on Omega first and 2048 flies the same one. Omega's open question, the push against
a measured depth, is answered here for the same code: `0.25 -/+ 0.2 delta` holds.
