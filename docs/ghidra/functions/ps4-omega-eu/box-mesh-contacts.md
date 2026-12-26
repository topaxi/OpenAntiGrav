# Omega's craft against the track: one contact a point, its depth along the probe (2026-12-22)

How a craft's box touches a wall in the Omega Collection, which decides the step a graze lands on. Read in
the 1.07 patch executable (Ghidra headless, image base `0x01000000`; addresses are 1.07's unless a row says
"base") and checked against the running original: one step of this engine's physics from every frame the
original recorded with a contact ([the measurement](../../../physics/omega-handling-ground-truth.md)).

## Names

| 1.07 | Base | Name | Confidence | Evidence |
| --- | --- | --- | ---: | --- |
| `0x01260b90` | `0x01253f00` | `Collision_TestBoxMesh` | 92 | the world step's box (`0`) against mesh (`5`) arm calls it; ten points, one ray each, up to ten records appended to `world+0x880`; both addresses sit `0xcc90` past their twin `Collision_TestObbSphere` |
| `0x01264ce0` | not located | `Collision_SegmentNearest` | 85 | a segment against a list of triangles; the nearest that faces the start; writes point, normal and material byte |
| `0x01344410` | not located | `Craft_CastProbes` | 90 | the craft's `vtable+0x60`, run for every body before any force: hull points, seven segments cast, then the opening clip |

## The contact test

The box points (`0x01260c40` on) are Pulse's ten in the order of the body's own rows, **left first**: lower left
front, lower left rear, lower right front, lower right rear, the same four above, then the two flanks a quarter
of the half-length ahead. Per point `s`, from the box centre `c`:

    for each triangle in the box's bounds, facing c, crossed by c..s:
        t = share of c..s before the triangle;  keep the smallest t
    if one was kept, with p = c + t (s - c) and n its unit normal:
        contact: point s, normal n, depth |s - p|

So **one contact a point**, against the nearest triangle, and **the depth is the length of the probe past the
triangle, not the distance to its plane**. The resolver still moves the body by `n * depth`
(`0x013496b0`). For a front corner against a wall alongside, whose probe meets the wall at a slant, that is 2.4 times
the perpendicular depth: the craft is thrown clear of the wall for several steps instead of one. There is no depth
limit and no test of where the point projects; Pulse has both ([collision.md](../psp-pulse-usa/collision.md)).

The records are resolved in that order after every body has moved. `Body_ResolveContact` reads the body the
last record left. Its angular part goes into the body-axis momentum (`body+0x210`), from which the rate is read
back through the world-axis tensor, so the rotation in and out cancels.

The pair table is inlined at the end: a craft against a wall class (`4`, `5`, `6`) takes a friction of `0.035`, or
`0.025` in the four modes of the Zone mask (`0x8181` on the mode less 6) and the Zone events of the 2048 campaign
(`0x016b05b0`, a list of eight names).

### Under the 2048 rules a touch is shared

`0x01260d20` and `0x0126189b` compare the mode word with `0x16` unsigned. Every race of the game's 2048 mode has a word
above it (`0x3ca91c25` and `0xeed6b92e` were read live, neither a mode id). Two passes over the ten records follow, in the
body's own axes (left, up, forward), before they are stored:

1. **The nose is turned.** A front or flank point with `t > 0.25` on a wall class, whose normal has `|up| < 0.2` and points
   to the point's own side by more than `0.3`, has the normal's sideways part multiplied by `-1.25`. With such points on
   both sides only the left's turn, unless the right's wall is at or nearer than the left's, which is the reverse
   of what the test seems meant for: kept as written.
2. **Points that touched together shorten their normals.** For every pair of corners along an edge of the box, both with
   `t > 0.2`, both normals keep the part along that edge and halve the other two. A flank with both its front corners takes
   `0.33` and leaves them `0.66`; with one, each takes `0.5`. The right flank's test reads the left lower corner's `t`
   where it means the right's; this engine reads the corners it shares with.

The shortened normal is used as it is: in the speed into the wall, the impulse, the tangential speed and the push-out.
Live on Altima the recorded normals of a head-on scrape are `0.500` to `0.503` long, one lower and one upper corner a side.

Confidence **95** for the test and **93** for the sharing (code read, and live within `0.01` units/s and `0.001` units on 190 of
the 191 single-step track contacts below; the last is the clip's step length, next section). The turned nose is read only, **78**: no captured row has it.

## The clip that opens a step

`Craft_CastProbes` ends by catching a craft that is about to cross a surface (`0x01344700` to `0x01344bec`), Pulse's pass
1 ([clip in collision.md](../psp-pulse-usa/collision.md)) with a law of its own:

    probe = v/|v| * 20, cut to the box's face as Pulse's 10 is
    seg   = v * dt + probe
    hit   = nearest facing triangle on centre .. centre + seg
    none, or 60 steps in a row caught:  run = 0, nothing happens
    f     = |end - hit| / |seg|
    s     = 1
    if ridden for more than 0.1 s:
        s = (2f)^2 below f = 0.5, else 1;  s += (1 - s) * max(0, 1 - 0.2 * run)
    position -= dt' * probe + s * (end - hit)
    v_i      *= (1 - |n_i|) * (1 - |down_i|) * f + (1 - f)          world axes
    run += 1

`run` is `craft+0x330`, the ridden time `craft+0x5f0` (zeroed in the air at `0x01343e8b`; `+0x5ec` counts the air),
`down` the located track's (`ship+0x8580`), `dt'` the craft's last step (`craft+0x2e0`), the same number at a fixed step. The hover probes are cast before the
clip, so the heights are those of where the last step left the craft; the forces read the slowed velocity.

It explains the one floor slam nothing else did. Falling at `33.6` units/s with the probes at `0.76` to `1.0`, the original's
next step ends `3.68` units/s and `0.40` units higher than the forces alone give; with the clip ours ends within `0.001` units/s, and `craft+0x330` counts to 1 on that very
frame. It counted on 8 frames of three captures: seven falls and one head-on wall hit. Confidence **93**.

[craft-update.md](craft-update.md) said the pass moves nothing; that was wrong.

## Against the running original

Single-step rows with a contact in the original's own ring, one step from each. The misses are ours against the original's next
frame: velocity in units/s, spin in rad/s, position in units.

| Capture | Contacts | Laws | Velocity p90 | Spin p90 | Position p90 | Contact missed / invented |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Venom, Modesto | 103 | before | `3.78` | `0.036` | `0.0086` | `11` / `3` |
| | | now | `0.0001` | `0.00005` | `0.0001` | `2` / `2` |
| Rapier, Modesto | 36 | before | `2.18` | `0.168` | `0.019` | `3` / `7` |
| | | now | `0.0019` | `0.0006` | `0.0003` | `1` / `2` |
| B Class, Altima, 2048 rules | 56 | before | `17.3` | `0.263` | `0.014` | `1` / `0` |
| | | now | `0.0003` | `0.00004` | `0.0001` | `1` / `0` |

What is missed now is not a wall: two reset volumes (class `7`, which this engine answers in its own reset pass) and two hits by
another craft, which the sweep does not place. What is invented is a contact already moving apart, which neither resolver acts on.

## The other titles

**2048 vs Omega: not checkable here** (the Vita executable is not on this machine), and the pass over `0x16` is by its name
2048's own: worth reading there first. **HD: not checked.** Its contact page took Pulse's test over; whether it keeps every triangle, how it
measures the depth and what its opening clip does are open in the handling thread. HD, 2048, Pure and Pulse fly as before.
