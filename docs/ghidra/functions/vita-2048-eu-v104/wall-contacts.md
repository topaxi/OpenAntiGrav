# 2048's wall contacts, counted on the running game (2026-12-23, wall-hits-2048)

Vita3K (v0.2.1 4285), EU v1.04, player input only through a virtual pad. **Verdict: our 2048
craft does not yet touch walls as the original's does, so its grind stays held back**
(`ImpulseLaw::grind_played`). The wall contacts differ most with the stick centred, where ours
slides along the wall for seconds. The original steps once per 30 Hz frame and our race steps at
60 Hz; that accounts for the long slide, not for the contact totals.

## What was read in memory

| Address | What | Confidence |
| --- | --- | ---: |
| `0x811c5c3a` | `Ship_UpdateCollisionCues`: the contact cue law, per ship (`r0`); reads `ship+0x5f54` (largest impulse), `+0x5f70` (the nose dot), counts down `+0x5f4c` (hit, `6`) and `+0x5f50` (grind, `1`) | 80 |
| `0x8151faec` | `g_collision_world`, a pointer to the collision world: record count `+0x7440`, records `+0x440`, stride `0x38`, as [craft-laws.md](craft-laws.md) reads them; a record's collider holds its body at `+0x08` | 85 |
| `0x8189bf3c` | race manager; the race clock at `+0x10e3c` advances once per frame | 85 |
| `0x81545468` | save block; `+0x3260e` Extreme, `+0x32664` Normal ([pilot-assist.md](pilot-assist.md)) | 85 |

The player's ship is the one in the craft array `0x818a6bf8` with `+0x58dc == 0`; its body is
`*(ship+0x5f84)` (position `+0x38`, velocity `+0x90`, rate `+0x1a0`, rows `+0x08`/`+0x18`/`+0x28`).
The frame's `dt` was `0.0333` s (median of every capture, longest `0.067`), so 2048 takes a frame in
one step of 1/30 s, as [craft-laws.md](craft-laws.md) "One Euler step" reads.

`Ship_UpdateCollisionCues` is HD's name for the same law term for term (floors 3, 18, 0.5; steps 25/50 and 4/8; waits 6 and 1), read by decompile only.

## Method

`scripts/vita-2048-wall-contacts.py`. The Queens Mall time trial (`2048 - Event 3-1`, class B, no
rivals), craft `feisar2048\3` (ours' default), throttle held (pad cross), the stick `A sin` with a
2.5 s period on the race clock, `A` of 1, 0.5 and 0. Each run is 30 s from the grid pose (the craft
put back between runs; a minute would pass the two-lap finish and hand the craft to the
autopilot). Pilot Assist is written to the save block and read back: **on** is Extreme, **off** is
both bytes clear. Every condition was captured twice. A frame is in contact when the player's
body owns a record with friction against the track.

Ours: the same event and craft, the same pose, stick and throttle, `set_pilot_assist` to match,
ticks paired into 30 Hz frames. Grind and hit starts on the original's side are its cue law run
over its own logged impulses, not counted voices.

## Half a minute, the original against ours

Frames in contact / episodes / longest (frames of 1/30 s) / grind starts / hits / mean speed.

| Stick, Pilot Assist | original | ours |
| --- | --- | --- |
| full, on | 60/28/8/35/12/145; 70/38/9/44/17/140 | 41/21/6/32/10/168 |
| half, on | 20/6/6/11/1/179; 22/7/8/9/3/179 | 26/11/6/18/6/177 |
| centred, on | 107/56/7/68/1/169; 91/57/8/66/2/169 | 54/5/37/23/1/181 |
| full, off | 283/72/31/166/16/106; 246/76/22/150/15/117 | 242/129/37/139/69/78 |
| half, off | 302/150/18/204/5/142; 246/115/20/163/5/148 | 239/30/50/222/12/145 |
| centred, off | 380/168/31/244/5/132; 333/170/14/230/3/135 | 629/17/379/612/3/81 |

The original hops along a wall (median episode 1 or 2 frames in every run). Ours leans and slides:
17 episodes against about 170 centred with assist off, one of them 379 frames long, at 81 units/s
against 133. With the grind on, that run would start 612 grinds against 244 and 230.

The grind columns are not like for like: the original's wait counts 30 Hz frames (at most about
450 starts in 30 s), ours counts 60 Hz ticks (about 900), which is part of that gap. Centred with
the assist on, ours starts a third as many as the original.

## One step against the original

Each captured frame's body stepped once by our `oag_physics::step` at the frame's `dt`
(`zz_contact_2048::zz_step_2048`, over the rows
`scripts/vita-2048-wall-contacts.py --flatten` writes). Position error is `0.0000` units at the median on most captures.
Over the 1,722 frames where both sides touch a wall:

| Ours built with | frames within 0.05 u/s of the original's velocity |
| --- | ---: |
| today's laws | 85 |
| the point rate not body-local | 29 |
| three Euler steps | 67 |

Frame by frame, today's laws are within 0.03 u/s where the variant is more than 0.15 off on 9
frames (point rate) and 6 (three steps); the reverse happens on none.

Most hit frames are not exact: the replay has no queued wall torque and drives the stick with
the sine, not the craft's own ramped steering (the likely cause, not isolated), which shows most on
the full swing. Six frames are asserted in `vita_2048_wall_contact_ground_truth`, picked because
ours matches them and a variant does not; turning either law off fails it. Their position
tolerance is 0.1 units, for a residual of up to 0.07 that is not explained. So the running game
supports both laws ([craft-laws.md](craft-laws.md)).

## The step rate, one cause

Our craft physics alone, from the same pose under the same stick, Pilot Assist off
(`zz_contact_2048::zz_rate_2048`), 30 s:

| Stick | original (two runs) | ours at 30 Hz | ours at 60 Hz |
| --- | --- | --- | --- |
| full | 283/72/31/106; 246/76/22/117 | 178/107/9/117 | 273/54/32/100 |
| half | 302/150/18/142; 246/115/20/148 | 151/74/24/163 | 274/41/50/119 |
| centred | 380/168/31/132; 333/170/14/135 | 169/66/16/163 | 657/14/399/78 |

(frames in contact / episodes / longest / mean speed). At 60 Hz this bare loop reproduces the race's
long slide; at 30 Hz the slide is gone and episodes are short. It does **not** explain the contact
totals: on the full and half swing 60 Hz is nearer the original's, and at 30 Hz ours touches less
than the original in all three and, centred, runs faster. Confidence **45** that the step rate is
what differs; that it makes the centred slide is what the table shows.

## Omega

The two laws are ported ([craft-laws.md](craft-laws.md), "Omega"). The 30 Hz frame is **not
checkable** here: shadPS4 gives no memory readout, and Omega's frame split was not read.

## Open

- **Try 2048's craft at its own 30 Hz** as an experiment, and find what else differs (the contact
  totals). A change to the simulation's tick is a design decision, not taken here.
- **The cue waits count 30 Hz frames** (`6` and `1`); ours count 60 Hz ticks, so 2048's hit cue can
  restart twice as soon. That `0x811c5c3a` runs once a frame is assumed, not read (60).
- After the countdown our craft rests at `(681.5, 261.2, 1261.7)`, the original's at
  `(671.3, 263.5, 1430.7)`: 169 units apart along the track. Not investigated.
- The captures come from two boots: four repeats (centred with assist off, the three with it on)
  are on the second.
