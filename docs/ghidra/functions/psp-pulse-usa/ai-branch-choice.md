# AI branch choice: which side of a fork an opponent takes

**Binary:** `pulse-psp` `BOOT.BIN`, image base `0x08804000`.

**Status:** read 2026-10-05 (ai-forks lane), decompile plus an
instruction-level read of every load-bearing branch. State 0's coin, the reset
past the merge and the state-2 re-commit were seen live on `05_Track` on
2026-12-11 ([below](#re-commits-on-05_track-measured-2026-12-11)); the rest is
not runtime-verified.
The same law was found, at the same structure, in three more binaries (Wipeout
2048, Wipeout HD/Fury, Omega Collection) - see [other titles](#other-titles).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x08854920` | `Ai_ChooseBranch` | 90 |
| `0x0887d39c` | `AiTrack_SampleAhead` | 80 |
| `0x08852318` | `Ai_Rand` | 90 |
| `0x08852334` | `Ai_RandUnit` | 90 |
| `0x0887d4d4` | `AiTrack_LocateOnSiblingPath` | 82 |
| `0x0887d5bc` | `AiTrack_NearestPointOnPath` | 80 |
| `0x0887d6c8` | `AiTrack_DescendToNearestPoint` | 80 |

## The law, in one paragraph

**Every opponent flips a fair coin at every fork, independently, every time it
reaches one.** When the craft's own track cursor enters a path whose exit
junction has an alternate successor, `Ai_ChooseBranch` draws `rand()` and keeps
**bit 8**: set, it excludes `next_alternate` (so the craft takes the primary);
clear, it excludes `next_primary` (so it takes the alternate). Nothing else
enters the choice in Pulse: not position, speed class, difficulty, the pilot,
the corridor, or anything authored per branch. The excluded path is then the
one argument every later walk of that craft's track honours, its lookahead
and its lap progress included, until the craft is past the merge.

## `Ai_ChooseBranch` (`0x08854920`)

Called from `Ai_Update` (`0x08853a80`) once per tick, right after the lateral
target (`FUN_08854e7c`). Returns at once unless `craft+0x360` is set (the same
gate `FUN_08854e7c` uses). Its state lives on the AI record:

| Field | Meaning | Written by |
| --- | --- | --- |
| `ai+0x58` | state: `0` undecided, `1` decided, `2` on the far side of the fork junction | this function |
| `ai+0x5c` | the path index the craft was on when the state last moved | this function |
| `ai+0x60` | the **excluded path**, `-1` for none | this function; `Ai_Construct` (`0x088536bc`) initialises it to `-1` (`param_1[0x18] = 0xffffffff`) |

The cursor is the craft's own, at `racer+0x248` (`{track, path_index, point,
point_ptr}`; `ai+0x00` is the craft's racer record, and `racer+0x248` is
`craft+0xad8`, the lap-progress cursor: see
[the sibling locate](#the-sibling-locate-where-the-search-starts-2026-12-11)); the path record is `track->paths + path_index * 0x20`, its exit
junction at `path+0x10`, and a junction's successors at `+0x08` (`next[0]`,
primary) and `+0x0c` (`next[1]`, alternate) - the layout of
[track.md](../../../formats/track.md#junctions).

**State 0** (`0x088549f4`-`0x08854a60`):

```text
088549f4: lw   s2,0x10(s1)        ; exit junction of the current path
08854a00: lw   a0,0xc(s2)         ; its alternate successor
08854a04: bne  a0,zero,...        ; no alternate -> nothing to choose
08854a1c: jal  0x08852318         ; Ai_Rand -> rand()
08854a24: andi a0,v0,0x100        ; bit 8
08854a2c: beql a0,zero,...
08854a30: _lw  s2,0xc(s2)         ;   bit set:   s2 = next_alternate
08854a38: _lw  s2,0x8(s2)         ;   bit clear: s2 = next_primary
08854a40: jal  0x0887d37c         ; AiTrack_PathIndex(s2)
08854a4c: sw   v0,0x60(s0)        ; excluded = that path
08854a58: sw   v0,0x5c(s0)        ; ai+0x5c = current path
08854a60: sw   a0,0x58(s0)        ; state = 1
```

The value stored is the path **not** to take: `AiTrack_SampleAhead` below takes
`next_alternate` exactly when `next_primary` is the excluded one. So bit 8 set
is "primary", clear is "alternate", each with probability one half - `rand` is
the newlib LCG ([prng.md](prng.md), confidence 95), whose bit 8 has period 512
and is balanced over it.

**The decision is made on entry to the path before the fork**, not at the
junction: state 0 fires on the first tick the craft's cursor sits on a path
whose exit is a fork. The whole of that path is driven already knowing which
side it will take.

**State 1** (`0x08854a6c`): waits for the cursor's path to differ from `+0x5c`
(the craft has crossed the fork junction), then records the new path in `+0x5c`
and moves to state 2.

**State 2** (`0x08854aa4`): if the cursor's path is neither `+0x5c` nor the
excluded path, the craft is past the merge: `+0x60 = -1`, state 0
(`0x08854ad4`-`0x08854ae0`). The next fork rolls afresh. Otherwise it is still
on the branch it chose (or, the `+0x60` comparison says, on the one it did not),
and the **re-commit** below runs.

### The re-commit: a craft knocked onto the other side keeps it

Still in state 2, from `0x08854ae4`. With the located record at `racer+0x260` (`craft+0xaf0`)
(position `+0x00`, down `+0x20`, lateral `+0x30`, half-widths `+0x44`/`+0x48`):

- `height = |dot(pos - rec.pos, rec.down)|` (`0x08854b24`-`0x08854b44`): how far
  the craft is off the record's lifted surface. This page read `+0x20` as the
  tangent until 2026-12-11; it is `down`
  ([below](#the-score-is-height-not-distance-along-2026-12-11));
- `across = (dot(pos - rec.pos, rec.lateral) + hw_left) / (hw_left + hw_right)`,
  folded to the excess outside `[0, 1]` - `0` inside the track, `x - 1` past the
  right edge, negative past the left (`0x08854b8c`-`0x08854be8`).

If the craft is **on the track** (`across == 0` and `height < 5.0`,
`0x08854c34`-`0x08854c60`) or **barely moving** (`craft->+0x94->+0x2b0 < 0.1`,
`0x08854c68`), nothing happens. Otherwise `AiTrack_LocateOnSiblingPath`
(`0x0887d4d4`) relocates a copy of the cursor on the sibling path (where that
search starts and what it measures:
[below](#the-sibling-locate-where-the-search-starts-2026-12-11)); if it found no
point (`0x08854ce0 lw a0,0x3c(sp)`, `beq a0,zero`) nothing happens; the same two
numbers are computed on the sibling's **control point** itself (`+0x20`
down, `+0x30` lateral, `+0x44`/`+0x48` half-widths), not on an interpolated
record, and if `|across'| * 10 + height' < |across| * 10 +
height` the craft is better placed on the sibling: the excluded path becomes the
current one and `+0x5c` the sibling (`0x08854e10`-`0x08854e58`). So a craft
shoved across the divider follows the side it is on rather than fighting its
way back.

### The re-commit runs one tick in eight (2026-12-11)

Read from the PSP USA `BOOT.BIN` (objdump, `.text` at `0x08804000`), confidence 90.
`Ai_ChooseBranch`'s only early-out ahead of its states is `racer+0x360`:
`0x08854930 lbu a0,0x360(a1)`, `bnezl` on, else `b 0x08854e5c` (return). That is the
round-robin byte `AiManager_Update` sets on one racer a tick, counting `0..7`
([ai-controls.md](ai-controls.md#the-round-robin-0x360-tick)). Its caller
`0x08853d28 jal 0x08854920` is unconditional. So states 0-2, the re-commit included, run
one tick in eight per racer, phased by its index in the racer table. **2048:
checked, differs**: its `Ai_ChooseBranch` (`0x8119ae90`) gates on the turn flag
`racer+0x988` (`0x8119ae9e ldrb.w r1,[r0,#0x988]`, `beq` to the return), which 2048 sets
every tick, so its re-commit runs every tick (ported, `wipeout_2048s_re_commit_runs_every_tick`).
**Omega: not read**: its `FUN_012c0480`'s entry gate is not read; ours follows Omega's
measured `every_tick` (false).

State 2's exits to `0x08854e5c` are the reset (`0x08854adc`), on-track-or-slow
(`0x08854c90 bnez`), no sibling point (`0x08854ce4 beqz`) and the compare
(`0x08854e00 c.le.s f20,f12; bc1t`). The own score is `|across| * 10`
(`0x08854ca8 mul.s`) plus `height` (`0x08854cbc add.s f20,f20,f22`), with nothing added
before the compare: **no margin**. No load in the block reads a grounded flag: **no
airborne test**. Nothing compares the sibling point with the own point's position:
**no mouth test**. Ours: `RaceSim::racer_tick`; the three guards it kept or dropped are
measured on [the AI page](../../../gameplay/ai.md#the-re-commits-guards-2026-12-11).

A third branch (`0x08854bec`-`0x08854c30`) applies only to the player's own
record (`ai+0xa8`, set by `Ai_Update` for `DAT_08b34418`'s craft) with `ai+0x21`
clear: if the player is on the excluded path, `+0x5c` and `+0x60` swap. That is
the autopilot following the player's own choice; it never runs for an opponent.

### The re-commit scores a projected record against a control point (2026-12-11)

Read from the PSP USA `BOOT.BIN` (objdump, `.text` at `0x08804000`) and checked against
the five captured re-commits below, confidence 88.

- **The craft's own side is a projected record.** State 2 loads `racer+0x260`
  (`0x08854ae8 addiu a0,s2,0x260`) and reads its `+0x00` position, `+0x20` down, `+0x30`
  lateral and `+0x44`/`+0x48` half-widths (`0x08854af0`-`0x08854ba4`). That record is
  `craft+0xaf0`, which `Craft_UpdateLapProgress` has `AiTrack_LocatePosition` write
  ([which cursor](#the-sibling-locate-where-the-search-starts-2026-12-11)): the craft's
  position projected onto the curve of its own path. The projection is
  [the grid walk's](../../../formats/track.md#locating-a-ship-on-the-track): the
  nearest control point (the cursor walks to it, `AiTrack_DescendToNearestPoint`,
  `0x0887d6c8`), the segment to its nearer neighbour, three Gauss-Newton steps from
  `t = 0.5` (`Spline_ProjectOntoSegment`, `0x0887c340`), `t` clamped to `0..1`, and every
  field blended there at `8190/8192` (`Spline_SampleSegment`, `0x0887c7e8`).
- **The sibling is a control point, not blended.** After `AiTrack_LocateOnSiblingPath`
  the block loads the cursor's point pointer (`0x08854cec lw a0,0x3c(sp)`) and reads the
  same four fields off that point itself (`0x08854cf0`-`0x08854da4`), so no `t` and no
  record scale.
- **At a road's ends.** The descent clamps its seed to `count - 2`, and the projection's
  window clamps onto the end point. The original's cursor also hops a junction at a
  path's end; a cursor that has hopped to a path that is neither `+0x5c` nor `+0x60`
  takes state 2's reset (`0x08854ad4`). Ours does not port the hop (as
  `oag_gameplay::grid_walk::project`); its stretch-end rule covers the same place.

**Measured.** At the five captured re-commits (`scripts/psp-fork-recommit.py`, captures
3-5), ours projected onto path 0 from the captured cursor point lands on that same
control point. It gives the original's own score `f20` to within 0.003, and path 1's
nearest control point gives `f12` to within 0.007. Scored at the nearest spline sample
instead, `f20` was up to 0.044 out and `f12` up to 0.105
(`ai_fork_split_ground_truth::the_fork_score_is_the_originals_at_its_captured_re_commits`).

**2048: checked, applies, ported.** `FUN_81214808` returns the sibling cursor's point the
same way ([the sibling locate](#the-sibling-locate-where-the-search-starts-2026-12-11)), and
ours runs one scoring for every title. **Omega: checked, applies for the own side;
sibling not read.** Its state 2 scores the same record fields, but which point its
sibling locate (`0x013819b0`) returns is not read.

### The score is height, not distance along (2026-12-11)

Lane `recommit-own-line-score`. **The re-commit's second term is the craft's
height off the located surface, not its distance along the track.** Confidence
**92**: an instruction read, and five captured re-commits reproduced to within
0.11.

**The read** (`BOOT.BIN`, Pulse USA, raw words with capstone; the VFPU words
are shown as words):

```text
08854ae8 addiu a0,s2,0x260      ; a0 = racer+0x260, the located record
08854aec addiu s2,s2,0x10       ; the craft's position copy
08854afc lv.q  C300,0(s2)       ; position
08854b08 0x608d8c8e             ; vsub: position - record.pos
08854b24 addiu a1,a0,0x20       ; record + 0x20
08854b28 lv.q  C200,0(a1)       ;   the axis
08854b34 0x6489880a             ; vdot with the offset
08854b40 lwc1  f22,0xd0(sp)
08854b44 abs.s f22,f22          ; f22 = |dot(offset, record[+0x20])|
08854b7c addiu a1,a0,0x30       ; record + 0x30, lateral: the across term
08854c48 lui   a1,0x40a0        ; 5.0: "on the track" is f20 == 0 && f22 < 5
```

`+0x20` of a `SplinePt` is `down`, `+0x10` the tangent
([track.md](../../../formats/track.md#a-located-sample-is-a-splinept-and-the-physics-reads-one);
`Craft_UpdateLapProgress` reads its tangent at `+0x10`). The located record and a
control point are both **lifted** 3.0 along `down` at load, so the term is the
craft's height off the road plus or minus 3.

**The check against the captures.** At five of the 2026-12-11 captures' re-commits
(captures 3-5, below), take the lap cursor's control point on path 0 and path 1's
control point nearest it in 3D, from our own spline (the same disc data), and
score the captured craft position against each:

| Cursor point | Craft position | Original `f20` | Height score | Original `f12` | Sibling height score | Tangent score (own) |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 52 | (-661.8, 31.8, -510.5) | 38.91 | 38.87 | 0.52 | 0.51 | 0.41 |
| 50 | (-651.2, 33.9, -519.3) | 32.77 | 32.76 | 0.87 | 0.86 | 2.04 |
| 45 | (-612.1, 41.4, -520.2) | 11.55 | 11.52 | 3.08 | 3.10 | 1.55 |
| 43 | (-603.8, 41.9, -517.4) | 8.08 | 8.03 | 2.62 | 2.64 | 2.96 |
| 56 | (-688.4, 29.3, -507.5) | 50.89 | 50.87 | 1.63 | 1.52 | 0.58 |

The craft is on path 1's deck, 6-48 units under path 0, inside path 0's width
in plan. So the tangent reading scores it as on path 0's road (under 3), and the
height reading gives the original's 8-51. Pinned by
`ai_fork_split_ground_truth::the_fork_score_is_the_originals_at_its_captured_re_commits`.

**Two consequences.**
- "On the track" means within the width **and** within 5 of the surface. A
  craft on a deck stacked under or over its committed side is off the track.
- The score is not local along a path. Over a whole stretch some sample's
  surface passes level with the craft, so a best score over a stretch is near 0
  anywhere. The original scores one record and one sibling point; scored the
  other way, ours flipped a craft between `05_Track`'s two sides at the merge
  every tick.

**Ours, measured after wiring it** (the original's driver at level 0, `05_Track`
forward, VENOM, seeds 1-4, the field of seven, whole races; `recommit_board`
with `OAG_AI=original`):

| Level | Re-commits per craft per lap | Ticks after touchdown (median, range) | Re-commit x (median) | Wall-contact ticks (seeds 1-4) |
| --- | --- | --- | --- | --- |
| Novice, before | 42 of 84 (0.50) | 93-166 (49-2759) | -775 to -818 | 20, 5628, 1, 70 |
| Novice, after | 45 of 84 (0.54) | 1 (1-64) | -650 to -665 | 15, 14, 56, 32 |
| Elite, before | 48 of 84 (0.57) | 60-133 (43-1295) | -763 to -813 | 84, 84, 1088, 73 |
| Elite, after | 48 of 84 (0.57) | 1 (1-2321) | -647 to -689 | 31, 32, 35, 34 |

The original: 0.61 per passage, at touchdown, x median -658. A range's long tail
is a re-commit far from any landing. Ours still never re-commits at the original's
pre-merge spot (path 0, points 215-220; 9 of its 262 passages).

**2048 and Omega: checked, applies; ours runs it on both** (shared
`RaceSim::recommit`; no 2048- or Omega-specific test pins the score, the matrix rows
above are measurements). Raw disassembly with capstone, 2026-12-11, confidence 85:
- **2048** (`eboot.elf`, `PCSF00007` patch v1.04, Thumb): the located record is
  `craft+0x8a8`. `0x8119b056 adds r0,#0x20` then `vld1.8 {d8,d9},[r0]` loads its
  `+0x20`, dotted with `position - record.pos` into `d8`; `0x8119b0b2 vabs.f32`;
  `0x8119b0da vmov.f32 d0,#5.0` and `vacgt` is the on-the-track test. The lateral is
  `+0x30` with half-widths at `craft+0x8ec`/`+0x8f0` (`+0x44`/`+0x48`). 2048's
  `0x107` control point agrees with Pulse's word for word up to `+0x58`
  ([track.md](../../../formats/track.md#wipeout-2048-authors-version-0x107-and-the-control-point-shrank-to-96-bytes)),
  so `+0x20` is `down` there too.
- **Omega** (`eboot.bin`, EU base, a fake-signed SELF read segment by segment;
  `FUN_012c0480`, the address the coin row below cites): record at `craft+0x8c0`;
  `0x012c350e vpermilps xmm1,[r13+0x8e0]` (`+0x20`) dotted with the offset, `vandps`
  with the abs mask into `xmm3`, compared against `5.0` (`0x0180124c`) at
  `0x012c35de`. The lateral is `+0x8f0` (`+0x30`), the half-widths `+0x904`/`+0x908`.
  After the sibling locate (`call 0x013819b0`) the sibling point's `[rax+0x20]` and
  `[rax+0x30]`, `+0x44`/`+0x48` are scored the same way, the across term times
  `10.0` (`0x01801264`). So Omega's state 2 is Pulse's, with the height term.

## The sibling locate: where the search starts (2026-12-11)

Read 2026-12-11 (`ai-sibling-locate-re`), headless decompile plus the
instruction listing of `0x0887d4d4`, `0x0887e464`'s filter, `0x0887d5bc`,
`0x0887d6c8`, `0x0887d37c` and `AiManager_SnapshotRacers` (`0x088352c0`).
**Not runtime-verified.**

**`AiTrack_LocateOnSiblingPath(track a0, cursor a1)`** (`0x0887d4d4`,
confidence 82, read whole at instruction level and the same function found in
2048, below):

```text
0887d514: lw a3,0xc(a2)        ; path's entry junction
0887d51c: lw a1,0x8(a3)        ; its next[0]; if that is this path, next[1]
0887d530: lw a3,0x0(a0)        ; else the exit junction's prev[0] if not this path
0887d544: lw a0,0x4(a0)        ;   then prev[1]
0887d564: jal 0x0887d37c       ; AiTrack_PathIndex(track, sibling) - a1 still holds it
0887d574: lv.q C400,0x0(a1)    ; a1 = cursor->point: the control point's position
0887d58c: li a3,-0x1           ; excluded path: none
0887d590: move t0,v0           ; restrict to: the sibling's index
0887d598: jal 0x0887e464       ; AiTrack_UpdateCursor(500.0, track, cursor, &pos, -1, sibling, 0, 0)
```

The sibling is found by topology (entry junction's other successor, else the
exit junction's other predecessor), but it only names the path to restrict to.
The **query point is the cursor's own control point** (`cursor[3] + 0x00`), not
the craft's position. `AiTrack_UpdateCursor`'s fifth and sixth arguments are
read from its body: `a3` is the excluded path (`local_58 != path`) and `t0`
restricts to one path (`local_5c == -1 || local_5c == path`). The function
returns `cursor[0] != 0`, which is always true (the track); the caller tests the
point instead. `AiTrack_PathIndex` (`0x0887d37c`) takes `(track, path)`:
`(path - track->paths) / 0x20`.

**Which cursor.** `ai+0x00` is the racer record
(`AiManager_AddDriver`, `0x08834c5c`: `*driver = &racer_table[i]`), and
`AiManager_SnapshotRacers` copies `craft+0x900..` to `racer+0x70..` every tick
(`0x08835450 addiu a2,a2,0x900` source, `0x08835458 addiu t0,t0,0x70`
destination). So `racer+0x248` is `craft+0xad8` and `racer+0x260` is
`craft+0xaf0`: the cursor and record `Craft_UpdateLapProgress` locates from the
body position (`0x08842af0 addiu a3,s0,0xad8`, `0x08842ae8 addiu s2,s0,0xaf0`),
honouring the excluded path `craft+0x8f0`. Confidence 85: two independent
reads agree (the copy's offsets, and the reader's use of `+0x248` as a cursor
with `+0x254` its point pointer). **The search starts at the craft's own
located point on the side it is committed to.**

**The search** (`AiTrack_UpdateCursor` with a restriction):

1. Candidates are the **three nearest paths** to the query point, cached per
   spatial-hash bucket; on a miss, `AiTrack_NearestPointOnPath` (`0x0887d5bc`)
   over every path, keeping three.
2. Each candidate is refined by `AiTrack_DescendToNearestPoint` (`0x0887d6c8`)
   from the bucket's point (or from the cursor's own point when the candidate
   is the cursor's path, which the sibling never is). Only the sibling passes
   the filter. **If the sibling is not among the three, no point is returned and
   there is no re-commit.**
3. If the found point is over `100.0` from the query, the search reruns with
   the hash bypassed (`t1 = 1`). `500.0` is passed through only.

**The metric is 3D Euclidean, height included**, in both helpers:

- `AiTrack_NearestPointOnPath(track, pos, path, &dist)`: a coarse walk of one
  path's control points by `vsub.q` and `vdot.t` over `xyz`, skipping ahead by
  `(d - best) / path.spacing` (`path+0x04`) points; returns the nearest point's
  index and its distance. Confidence 80, read whole.
- `AiTrack_DescendToNearestPoint(track, pos, path, seed, &dist)`: from `seed`
  (clamped to `count - 2`), steps toward whichever neighbour is nearer in 3D
  squared distance until it stops getting nearer; returns the index and the
  distance. Confidence 80, read whole.

**The law, in short.** The re-commit compares the craft's own located record
against **one point** on the sibling: the sibling control point nearest, in 3D,
to the craft's own located control point. It is not the sibling point that
scores best, not the point nearest the craft, and not the point nearest the
driver's progress index. The score (`fit`) has no height term; the search that
picks the point does.

**Wipeout 2048: checked, applies, not wired** (decompile only, 80). `FUN_81214808`,
called from `Ai_ChooseBranch` (`0x8119ae90`) with a copy of `craft+0x898..+0x8a4`
(2048's lap cursor), is the same function: the same topology walk, then
`FUN_81214150(cursor point's xyzw, 500.0, track, cursor, -1, sibling index, 0, 0, -1)`,
returning `cursor point != 0`.

**Omega: the score is read, the sibling locate is not.** State 2's off-track test and
score are Pulse's
([below](#the-score-is-height-not-distance-along-2026-12-11)), and the sibling is
located by `call 0x013819b0` at `0x012c365a`. That callee is a path walk without the
topology-then-`500.0` shape, so how it picks the point is not read. The next read is
`0x013819b0`: look for the entry-junction `+0x08`/`+0x0c` and exit-junction
`+0x00`/`+0x04` loads beside a `500.0` constant.

**What ours does** (`RaceSim::recommit`, `crates/raceplay/src/routes.rs`): the
original's two records
([the re-commit scores a projected record against a control point](#the-re-commit-scores-a-projected-record-against-a-control-point-2026-12-11)),
the craft's own record seeded from the committed line's sample nearest it within the
driver's search window (ours: our analog of the lap cursor, which honours the excluded
path). The sibling is searched among its stretch's control points only (the original's
rule, without the three-nearest-paths gate). A point at either end of its stretch is no
candidate: the craft is not alongside that stretch but before or past where it joins the
ring. Ours, forced by 2048 `mall`, where a route sharing the fork merges behind a craft
on the ring. Re-committed onto that route's last point, the driver ran off its end back
to the merge every tick, and the original driver's field never finished (pinned by
`vita_2048_original_ai_ground_truth::the_field_finishes_mall`). Omega: checked, applies,
not separately tested: Omega ships the same `environments2048/mall` and runs the same
code, but no test races its field there. Ours, kept: a sibling must win by
`RECOMMIT_MARGIN` (1.0; the original's `<` is strict) and no re-commit runs in the air,
each standing in for a named cause of ours
([the re-commit's guards](../../../gameplay/ai.md#the-re-commits-guards-2026-12-11)).
It runs on the racer's turn tick (one in eight on Pulse). The mouth rule (a sibling
point within a track width of the driver's own line point skipped) stays, ours, standing
in for 2048 `sol`'s route 1 and gap being undrivable by our craft.

Both experiments below scored along the tangent, before `+0x20` was read as
`down` ([the score is height](#the-score-is-height-not-distance-along-2026-12-11)).
Their regressions are judged under that misreading and are worth re-running
against the height score.

### Tried 2026-12-11, not wired: the sibling point nearest the located point

Variant C, as an experiment:
- **Anchor:** the own-line sample nearest the craft over the whole own line, our
  analog of the lap-progress locate. A route's line leaves the bypassed ring out,
  as the excluded path does.
- **Candidate:** one per sibling, the sample nearest the anchor in 3D.
- **Score:** `fit`, with the window, the margin and the mouth rule kept. Dropping
  the mouth rule changed nothing on subway.

Anchoring at the driver's index window instead failed the shove test
(`ai_fork_split_ground_truth`): the anchor sat 76 units from the craft. So the
whole-line anchor is ours, and the regressions below are not separated from that
choice.

| Row (Elite, fwd, null 0 unless noted) | Old contact ticks | C contact ticks | Respawns old/C | Mean lap old/C (s) |
| --- | --- | --- | --- | --- |
| Omega subway, lone VENOM | 260 | 0 | 0/0 | 70.38/68.43 |
| Omega subway, field VENOM | 329 | 0 | 0/0 | 72.62/71.66 |
| Omega park, lone VENOM | 52 | 1088 | 0/2 | 69.94/70.33 |
| Omega park, lone FLASH | 117 | 1392 | 0/2 | 61.40/61.48 |
| 2048 park, lone FLASH (2 nulls) | 158 | 1920 | 0/2 | 59.25/57.94 |
| 2048 cathedral, lone VENOM | 224 | 1041 | 0/0 | 67.53/82.03 |
| 2048 altima, field VENOM | 49 | 496 | 0/0 | 69.31/69.31 |
| Pulse `05_Track`, field VENOM (3 nulls) | 726 | 5145 | 0/3 | 38.60/34.82 |

The Zone `05_Track` deck test ends at shield 94.05 of 95 under C, against 95 under
the old law (with no re-commit at all it ends at 10.9, on lap 1). C re-commits at
tick 808 where the old law did at 797. Pulse Novice was bit-identical at all six
nulls; Pulse Elite at three of six.

**Park's mechanism (traced, Omega lone VENOM):**
1. At tick 4890, near the fork mouth (own score 0.07), both laws move the craft
   onto route 3. It stays on the ring side.
2. At tick 4953 the old law moves it back: best ring sample 2.49 against its own
   2.50.
3. Under C, the ring sample nearest the route-3 anchor (49 units away, the craft
   35.7 units from the anchor) scores 5.62. The craft stays committed to route 3
   while it drives the ring, and from tick 4984 the contacts run on.

Only park was traced; the other rows are inferred to be the same class.

### Tried 2026-12-11, not wired: the whole of state 2

The whole of state 2 was ported as one experiment (lane `ai-choosebranch-port`), against
a path-level lap locate, and measured against the law on main on the same binary. **It is
not wired**: it removes subway's wall contacts on both titles that ship it, but it
roughly doubles park's and adds respawns on 2048. The decision law is not where ours
and the original part; see "What it shows" below.

**What was ported, and how our lines map onto paths:**

- **The paths.** Our spline table lays every `AiTrack` path's samples out
  contiguously, four to a control point. So every sample has a path, a route line's
  own samples are its paths' samples in order, and the ring line is the primary
  paths' samples. The mapping is exact at the path level. The fork's two sides are
  the ring's path at the route's split (the primary successor) and the route's
  first own path (the alternate). Excluded is the side the craft is not committed
  to: the alternate on the ring, the ring's path on a route. Excluded is taken
  from our committed line, not from the coin; our driver moves onto a route's line
  only `SWITCH_SAMPLES` short of the split.
- **The lap locate** (`Craft_UpdateLapProgress`'s cursor, `craft+0xad8`): the sample
  nearest the craft in 3D, lifted, on any path but the excluded one. **Where it
  cannot be exact**: the original projects onto the curve. It refines from last
  tick's point on its own path, and elsewhere from a spatial hash's three cached
  paths ([track.md](../../../formats/track.md#locating-a-ship-on-the-track)). Ours
  keeps no state; the two differ only where a path doubles back within reach of
  itself.
- **State 2's reset** (`0x08854aa4`-`0x08854ae0`), when the cursor's path is neither
  side. How a reset moves our driver is ours: onto the line holding the cursor's
  sample, unless the driver's own line already holds it. A route's line runs on
  round the ring from its merge, so a craft past the merge stays on its line until
  the line wraps, as before.
  - A first version moved a route driver onto the ring as soon as the cursor
    reached the ring past the merge.
  - The craft was still beside the ring's other side of the fork. The driver's
    windowed search then found that side, on another road, and steered off the
    edge: 10 of 11 respawns on 2048 cathedral's field were that (cause
    `Beneath`).
- **The sibling locate**, as read above: the sibling's control point nearest the
  cursor's own control point in 3D, among the three nearest paths. The hash is not
  ported; ours always scans, so the rescan past `100.0` has nothing to add.
- **The score**: `fit` on the cursor's sample against `fit` on the sibling's raw
  control point, strict `<`, no margin, no mouth rule.
- **The cadence.** One tick in eight per craft, phased `(tick + slot) % 8 == 0`;
  the phase is ours.
- **The airborne guard** was kept as ours. The original has none. On `05_Track`
  the guard is not what delays ours' re-commit: ours touches down where the
  original re-commits and then waits about 1.5 s more
  ([measured](#re-commits-on-05_track-measured-2026-12-11)).
- **2048: checked, applies, not wired.** Its state 2 reset and off-track re-commit
  are Pulse's ([the 2048 page](../vita-2048-eu-v104/ai-branch-choice.md)), and the
  port is title-agnostic, so it ran on 2048's circuits unchanged. 2048's extra
  on-track rule keys on the player's craft (`craft+0x58dc == 0`), so an AI-only
  sweep never meets it; it stays unported. **Omega** inherits by lineage;
  `FUN_012c0480`'s state-2 block was not read.

**Measured, the law on main against the port, the same binary** (30,000 ticks, every
circuit, lone VENOM, lone FLASH and field VENOM, forward). Coverage: Pulse Elite and
Novice at 6 null perturbations each, 2048 Elite at 2, Omega Elite at 1, plus Omega park
and subway at 3. The law-on-main column reproduces `ai-ff-finish`'s law runs byte for
byte where compared: every Pulse Elite null-0 row, Omega Elite null 0's lone park and
subway rows, and 2048 Elite's park, cathedral and altima rows at nulls 0 and 1e-4. Contacts are summed over every craft in a row
for one null. Shield is reported twice: lost per lap, and the pool when the run
stopped.

| Row (Elite, fwd) | Nulls | Contacts main → port | Respawns | Mean lap (s) | Lap shield | End shield |
| --- | --- | --- | --- | --- | --- | --- |
| Omega subway, lone VENOM | 0, 3e-4, -3e-4 | 260, 370, 0 → 2, 0, 4 | 0 → 0 | 70.38 → 68.61 (n0) | 0 → 0 | 105 → 105 |
| Omega subway, field VENOM | 0, 3e-4, -3e-4 | 1387, 1418, 1112 → 11, 28, 34 | 0 → 0 | 71.66 → 71.02 (n0) | 18.3 → 19.2 (n0) | 59.2 → 58.0 (n0) |
| 2048 subway, field VENOM | 0, 1e-4 | 817, 246 → 43, 133 | 0 → 0 | 65.90 → 65.54 (n0) | 19.5 → 12.4 (n0) | 90.3 → 113.7 (n0) |
| Omega park, lone VENOM | 0, 3e-4, -3e-4 | 52, 57, 55 → 103, 112, 80 | 0 → 0 | 69.94 → 71.05 (n0) | 0 → 0 | 105 → 105 |
| Omega park, field VENOM | 0, 3e-4, -3e-4 | 137, 361, 193 → 349, 747, 236 | 0 → 3 | 71.53 → 71.99 (n0) | n/a → 34.6 (n0) | 27.1 → 38.4 (n0) |
| 2048 park, field VENOM | 0, 1e-4 | 5, 7 → 346, 67 | 0 → 0 | 64.83 → 65.48 (n0) | 15.0 → 13.2 (n0) | 95.6 → 106.3 (n0) |
| 2048 park, lone FLASH | 0, 1e-4 | 116, 42 → 65, 72 | 0 → 0 | 59.55 → 59.03 (n0) | 0 → 5.8 (n0) | 155 → 131.8 (n0) |
| 2048 cathedral, lone VENOM | 0, 1e-4 | 224, 136 → 1465, 136 | 0 → 1 | 67.53 → 65.85 (n0) | 0 → 4.9 (n0) | 155 → 140.4 (n0) |
| 2048 cathedral, field VENOM | 0, 1e-4 | 179, 129 → 2568, 116 | 0 → 1 | 64.17 → 66.47 (n0) | 6.0 → n/a (n0) | 138.2 → 133.0 (n0) |
| 2048 bridge, lone FLASH | 0, 1e-4 | 13, 0 → 1890, 0 | 0 → 0 | 81.58 → 100.13 (n0) | 0 → 0 | 155 → 155 |
| 2048 arena, field VENOM | 0, 1e-4 | 153, 355 → 1034, 499 | 0 → 2 | 59.36 → 58.51 (n0) | 13.4 → 11.5 (n0) | 118.7 → 105.9 (n0) |
| 2048 square, field VENOM | 0, 1e-4 | 86, 107 → 814, 211 | 4 → 1 | 56.39 → 58.22 (n0) | 18.3 → 24.9 (n0) | 90.7 → 109.3 (n0) |
| 2048 subway, lone VENOM | 0, 1e-4 | 0, 0 → 167, 126 | 0 → 2 | 66.51 → 64.78 (n0) | 0 → 1.0 (n0) | 155 → 152.0 (n0) |
| 2048 altima, field VENOM | 0, 1e-4 | 638, 375 → 606, 405 | 0 → 0 | 70.75 → 70.47 (n0) | 10.0 → 7.9 (n0) | 121.0 → 129.4 (n0) |
| Pulse `05_Track`, field VENOM | 3 of 6 moved | 511, 270, 553 → 495, 326, 503 | 0 → 0 | within 0.07 s | within 2.2 | within 6.4 |

`n/a` is a mean over laps that includes a run with no completed lap. Pulse Elite was
bit-identical at 3 of 6 nulls, Novice at 2 of 6. Only `05_Track` moved on Pulse, inside its own spread (Novice by
at most 9 contact ticks a run, no respawns). The lone board
(`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`)
is identical, all twelve clean, under both. The Zone `05_Track` deck test follows the
deck but ends at shield 93.1 of 95 (94.25 with the cadence off), so it fails its
"shield untouched" assertion. The shove test
(`a_craft_shoved_onto_the_other_side_of_a_fork_follows_that_side`) fails only on the
cadence: it runs one tick, which is not slot 1's turn, and passes with the cadence off.

**What it shows:**

1. **The reset is not how park's wrong commit is left**, in ours, measured. On Omega park (lone VENOM, null 0) the craft is re-committed
   onto route 3 at the fork mouth: at tick 4887 it scores 0.79 on the ring's record
   (just past the ring's edge), and route 3's control point scores 0.00. The ring path is then excluded, so
   the lap cursor stays on route 3's path, `own`, and state 2's first test never
   fires. The craft is pinned in the gap between the two roads from about tick 4991
   to 5103, until the sibling scores 3.87 against its 4.44. 2048 park's field shows
   the same thing at the same mouth (slot 1 at 4735, slot 7 at 8265). For the
   original this is an inference from topology, not runtime-verified: with the ring
   path excluded and route 3's path its own side, its lap cursor cannot land on a
   third path while the craft sits between those two. So the reset cannot be the
   way out there either (confidence 65: the static read of state 2 at 84, and a
   stateful projection that could behave differently in the gap).
2. **Cathedral: a craft pinned on a fork nose stays pinned.** 2048 cathedral, lone
   VENOM, null 0: at tick 7326 the craft meets the second fork's divider at ring
   index 1098, 111 to 17 u/s in one tick. It stays at 1099-1100 until it is put back.
   The field run at the same null shows the same pin: slot 1, index 1099, put back at
   tick 5737 with cause `Stalled`. Its own record scores 0.66-2.3; the sibling's control point nearest
   the cursor's point scores about 15. Main's re-commit searches every sibling
   sample in a window, so it finds one that scores better, and the craft steers off
   the nose. **That search is ours, and it is a rescue the original's rule does not
   make.**
3. Both decisions follow the original's rule as read (82-84, not runtime-verified).
   What goes wrong is our driver after the decision: a re-commit at a mouth, and a
   craft pinned head-on. Main's wider search hides both.

**What would settle it** was whether the original re-commits at its forks in normal
racing: rare would put the difference in our lateral line at the mouths, frequent
in our steering after a re-commit. Measured below: **frequent**.

The measured effects of the law on main are in
[the AI page](../../../gameplay/ai.md#branch-choice-at-a-fork).

### Re-commits on `05_Track`, measured (2026-12-11)

Lane `fork-recommit-capture`. **The original re-commits on about six of every ten
fork passages on `05_Track`, more often than ours (about five in ten), and in the
same direction.** Almost every craft the coin sends to the primary side (path 0)
is moved onto the alternate (path 1). The move does not happen at the fork mouth:
it happens about 50 control points into the branch, where the craft comes down
onto path 1's deck. By this page's rule, the difference is therefore **our
steering after a re-commit, not our lateral line at the mouths.** Ours also
re-commits later. Its craft land at the same place, but ours re-commits 34-183
ticks after touchdown (median about 92), about 125 units further along the deck.
The delay is ours' own-line score, not the airborne guard. (Since 2026-12-11 ours re-commits at touchdown: the score read the wrong axis,
[the score is height](#the-score-is-height-not-distance-along-2026-12-11).)

**Scenario, the same on both sides.** Pulse PSP USA, Single Race, de Konstruct
Black (`05_Track` forward), VENOM, weapons on, the player (Assegai) parked on the
grid with no input, seven opponents.
- The original's `g_skill_level` (`0x08b31044`) read `0` live on every capture
  (AI DIFFICULTY EASY), with `g_weapons_enabled` `1`.
- Ours ran the original driver at level `0` (`use_original_ai(None, 0)`,
  `Difficulty::Novice`), seeds 1-4, 11,000 ticks.
- The circuit was checked by the player's start: the back of the grid, at
  (21.01, -17.44, -65.43) in the original and (20.78, -17.44, -65.57) in ours on
  `05_Track` forward. Ours on the reversed layout puts the player at
  (-40.23, -16.40, -193.26).

**Topology, read live** from the lap cursor's track. `05_Track` has three paths:
path 2 (490 control points) ends at a junction whose `next[0]` is path 0
(254 points, primary, our ring) and `next[1]` is path 1 (258 points, alternate,
our route 1). Both merge back into path 2. So each lap has one fork passage and
one coin.

**Instrument, the original.** PPSSPP v1.20.4, software renderer, debugger port
47896. Recorded by `scripts/psp-fork-recommit.py capture`:
- A halting execution breakpoint at `0x08854e10`. That is the first instruction
  of the re-commit block, past the `c.le f20,f12; bc1t` skip, and the next store
  is `0x08854e1c sw v0,0x60(s0)`. Each hit records the slot (from `s0`), the lap
  cursor (`racer+0x248`: path and point), the body's position and velocity, and
  the two scores: `f12` is the sibling's, `f20` the craft's own.
- A snapshot of every racer's `ai+0x58/+0x5c/+0x60` every 4 s of wall clock. Each
  entry into state 1 is one coin and opens one fork passage.
- A second, independent counter: logging write memchecks on every `ai+0x60`. They
  logged on one capture of five, and there they agreed exactly with the
  breakpoint: 14 re-commit writes (`0x08854e1c`) against 14 breakpoint hits,
  28 coins (`0x08854a4c`) and 28 resets (`0x08854ad8`), four of each per
  opponent. No other PC wrote `ai+0x60`. Why the other four captures logged
  nothing is not known.
- A coin is first seen at path 2, points 4-57, right after the reset: on entry
  to the pre-fork path, as read above.

**Instrument, ours.** Two uncommitted `eprintln!`s, one at the coin in
`RaceSim::step_branching` and one after `RaceSim::recommit` picks a sibling, plus
`ai_contact_duration_board` filtered to `dekonstruct-black`. Two runs printed
identical events.

**Threshold, fixed before the original was captured.** Ours gave M = 0.45
re-commits per passage over the whole run. Frequent is R >= M/2; rare is
R <= M/5 over at least 40 passages.

| Original capture | Boot | Race laps | Passages | Re-commits | Per passage | Primary coin: re-committed | Alternate coin: re-committed |
| --- | ---: | --- | ---: | ---: | ---: | --- | --- |
| 1 | 1 | 7-13 (armed mid-race) | 49 | 29 | 0.59 | 24 of 30 | 3 of 19 |
| 2 | 1 | 1-10 | 70 | 46 | 0.66 | 41 of 41 | 5 of 29 |
| 3 | 1 | 1-3 | 21 | 14 | 0.67 | 14 of 14 | 0 of 7 |
| 4 | 1 | 1-8 | 52 | 34 | 0.65 | 23 of 24 | 6 of 28 |
| 5 | 2 | 1-10 | 70 | 38 | 0.54 | 29 of 30 | 6 of 40 |
| **All** | 2 | | **262** | **161** | **0.61** | **131 of 139 (94 %)** | **20 of 123 (16 %)** |
| **Ours**, seeds 1-4 | | 1-4 | 106 | 48 | 0.45 | 44 of 51 (86 %) | 4 of 55 (7 %) |

Per race lap, laps 1-3 (original captures 2-5, ours seeds 1-4; 28 passages each):

| Race lap | Original re-commits | Ours re-commits |
| ---: | ---: | ---: |
| 1 | 20 | 12 |
| 2 | 17 | 16 |
| 3 | 15 | 14 |
| **1-3** | **52 of 84 (0.62)** | **42 of 84 (0.50)** |

A passage holds at most one re-commit, except twice in the original (capture 1).
The primary and alternate coins split 139 to 123 over all five captures. Capture 1
alone read 30 to 19, so a single capture's split says little.

**Where, and when.** The world positions are from captures 3-5 and ours seeds 1-4:

| Re-commit | Where | Vertical velocity |
| --- | --- | --- |
| Original, path 0 to path 1 (65) | cursor path 0, points 47-64; x -737 to -604 (median -658), y 25-42 | -63 to 0 u/s (the deck falls toward -x) |
| Ours, touchdown on the deck before those re-commits (43) | ring samples 168-253 past the split (42-63 control points); x -732 to -595 (median -654), y 27-43 | landing |
| Ours, ring to route 1 (44) | ring samples 228-356 past the split (57-89 control points), one at 587; x -840 to -698 (median -783), y 26-40 | grounded, 34-183 ticks after touchdown (median about 92) |
| Original, path 1 to path 0 (12) | cursor path 1, points 50-53; y 67-75 | -10 to 22 u/s |
| Ours, route 1 to ring (4) | x -894 to -856, y 101-107 | grounded |
| Original, path 0 to path 1 before the merge (9) | cursor path 0, points 215-220; x -736 to -705, z 177-206 | -11 to 7 u/s |
| Ours, the same place | none | |

The original's own score (`f20`) at a re-commit is 8 to 71 (median 37) against
the sibling's 0.2 to 3.1. So a craft committed to path 0 is far off path 0's road
and on path 1's when it is moved.
- **The original moves it at touchdown.** At each re-commit its height is 1 to 5
  units above the lowest height ours' grounded craft read at the same x (deck
  y 26.2 at x -700, 30.6 at -660). The negative vertical velocity is the deck's
  fall toward -x, not a flight.
- **Ours lands at the same place** (median x -654 against the original's -658)
  and then holds the move 34-183 ticks. Ours scores its own line by the best
  sample in a 48-sample window either side, less `RECOMMIT_MARGIN` (1.0). At
  ours' re-commits that came to 0.0-0.4. The original scores the lap cursor's
  record, which stays on path 0, at 8-71. So ours' windowed own score reads a
  craft on the other deck as nearly on its line. Its airborne guard is not the
  cause: every one of these re-commits came after touchdown. Measured with a
  per-tick print of each ring-committed craft's airborne state from the split
  to the deck (seeds 1-4, the same run).
- Ours never re-commits at the pre-merge spot (path 0, points 215-220). (Our mouth rule hides them; without it ours makes 3 in 84 craft-laps at level 0. The rule stays for 2048 `sol`: [the re-commit's guards](../../../gameplay/ai.md#the-re-commits-guards-2026-12-11).)

**What this settles, and what it does not.**
- On `05_Track`, re-commits are frequent in the original (0.61 per passage, all
  five captures 0.54-0.67). That is not below ours (0.45-0.50), so a mouth rule
  that makes ours re-commit less would move ours away from the original. The gap
  is in what ours does after a re-commit, and in when it makes one: ours' own
  score holds the move about 1.5 s past the original's.
- Confidence **88** for the rate and the direction: a runtime trace on one binary,
  five captures on two boots, and two independent counters that agree exactly on
  the one capture where both logged. **85** for the location and the
  touchdown reading: positions from three captures, compared in world space.
- Not measured: Omega park and 2048 cathedral, where the regressions in "Tried
  2026-12-11, not wired: the whole of state 2" live. Other classes, other
  difficulties, and a driving player were not measured either. This is one
  circuit with one fork.

**Reproducing.**
1. Boot your own PPSSPP: `scripts/ppsspp-start.sh <lane> <display> <port> <image>`.
2. Walk to the race with `psp-drive.py menu --single-race --weapons-on --unlock
   --track-down 9` from a fresh profile. That lands on De Konstruct Black; check
   the player's start against the one above.
3. Restart the race (`psp-drive.py restart`), then capture:
   `scripts/psp-fork-recommit.py capture --port <port> --log <lane>/pp/ppsspp.log
   --out <file> --wall 430`.
4. Summarise with `scripts/psp-fork-recommit.py summary <files>`.
5. For ours, add the two prints described above and run `OAG_SWEEP=1 OAG_SEEDS=4
   OAG_CLASSES=venom OAG_TICKS=9000` on `ai_contact_duration_board`, filtered to
   `dekonstruct-black`.

### Re-commit and the Autopilot

Fixed 2026-12-11. An opponent flown by its Autopilot pickup was steered twice a
tick: once from `Race::step_opponents` with this project's sibling rule, and again
from `original_autopilot_controls` with the original's. So on those ticks states
0-2 and the re-commit both ran twice, first with `original = false` and then with
`original = true`. Now `RaceSim::steer_opponent` steers once:

1. States 0-2 (the coin, the move onto a route, the move back past the merge) run
   first. They do not depend on which driver flies.
2. Whether the original's autopilot flies the craft this tick is decided next
   (`RaceSim::opponent_autopilot_flies`): it holds an Autopilot and is not on a
   jump's run-up.
3. The re-commit runs once, with the sibling rule of the driver that flies. Since 2026-12-25 that
   holds for the original's own field too, not only for its Autopilot: until then the field took
   this project's rule (`docs/gameplay/ai.md`, "The re-commit's guards").

**Why the original's rule is the one kept on a flown tick.** `original` means
"the original's driver flies the craft this tick". That driver reads no speed
plan, so it follows the craft onto any route, planned or not. That is the
re-commit the original makes (`Ai_ChooseBranch`'s state 2 has no notion of a
plan), and the Autopilot stint is the original's driver on that craft. This
project's planned-only rule is wrong for it: a craft the original flies has no
route plans to rely on, and under that rule a Zone craft that fell short of
`05_Track`'s first jump onto route 1's deck kept steering at the ring 60 units
above it and ground the wall until its shield was gone (`RaceSim::recommit`). The
FireLaw rule (ours everywhere, the original's only with Racebox and the
original AI, and in the original campaign) is about which driver the field
runs. Here the original's driver is already flying the craft, so the
re-commit is the one that driver makes. On a run-up tick the stint is
released, this project's driver flies, and its own rule applies. Main ran
`false` then `true`, so the last word was already the original's. Keeping
`true` keeps what main ended on, without the first pass.

**What changed, measured** (Pulse VENOM, `opponent_autopilot_sweep`, same seeds
before and after):

- **No Autopilot stint, no change.** Ten 12,000-tick races (Pulse `05_Track`
  weapons off with the switch on, `05_Track` and `01_Track` with the switch off,
  2048 `altima` both ways; Novice and Ace) hash identically tick for tick to the
  parent commit.
- **Field races, the same to the printed digit.** Whole-race rows (lap, finish,
  wall-contact ticks, respawns, per-lap and end shield) on Pulse `05_Track` and
  2048 `altima`, seeds 1-4 at Novice and Ace, are the same before and after. That
  holds with natural pickups (0-8 stints a race) and with every opponent handed
  an Autopilot every 300 ticks (153-289 stints a race).
- **One tick of coin timing.** With every opponent always on its Autopilot, the
  per-tick hashes differ on 20 of 12,000 ticks on `05_Track` (Novice) and agree
  at the end. Every one is the same event: a craft leaves route 1 at its merge
  onto ring index 1016-1017, which is on the next fork's pre-fork path. The
  second pass on main threw that fork's coin on the merge tick. The single pass
  throws it on the next tick, as for every craft not on its Autopilot. The draw
  is the same (the stream is per craft and per visit), and so is everything
  after it. The doubled re-commit itself changed no hashed state in any run.

So the fix is a cost and consistency fix: one steer per craft per tick
(`an_opponents_autopilot_steers_it_once_a_tick`), not a change a player sees. The
player's own Autopilot (`RaceSim::autopilot_controls`) still steers twice on a
tick where the original's driver cannot fly it (`drive_original_autopilot`
returns `None` after the steer) and this project's takes over. That is a rare
fallback, and it is left open.

## Who honours the excluded path

`Ai_Update` copies `ai+0x60` into **`craft+0x8f0`** every tick (`0x08853c08`
region: `*(param_2[1] + 0x8f0) = param_2[0x18]`; the player gets `-1` unless
`ai+0x21`). Three callers then pass `craft+0x8f0` as `AiTrack_LocatePosition`'s
`excluded_path` argument (`t0`, see [track.md](../../../formats/track.md#locating-a-ship-on-the-track)):

| Caller | Instruction | What it locates |
| --- | --- | --- |
| `Craft_UpdateLapProgress` (`0x08842a18`) | `0x08842af4 lw t0,0x8f0(s0)` then `jal 0x0887ce78` | the craft's lap progress cursor `craft+0xad8` |
| `Ship_UpdateRespawn` (`0x08847914`) | `0x08847aac lw t0,0x8f0(s0)` then `jal 0x0887ce78` | the respawn point |
| `FUN_0883ff6c` | `0x0883fff8 lw t0,0x8f0(s0)` then `jal 0x0887ce78` | the same shape as the respawn call, radius `500.0` |

**So lap progress is read off whichever branch the craft is on.** The progress
value is the point's own `+0x40` field (normalised arc position round the
circuit, [track.md](../../../formats/track.md#control-points)), which the
exporter authors on a branch's points as well as the primary's: a craft on
either side reads a progress on the same scale, and no lap is gained or lost.

## `AiTrack_SampleAhead` (`0x0887d39c`)

`(track, out[], cursor, distances[], excluded_path, count)`. Walks forward from
the cursor point by point, summing each point's `+0x67` byte (the
`dist_to_prev` the loader writes), and records the point where the running sum
first exceeds `distances[i] * 20.0`, for `count` distances. At a path end it
takes the exit junction's `+0x08` successor, **or `+0x0c` if `+0x08` is the
excluded path** - the traversal recorded in
[track.md](../../../formats/track.md#topology-a-graph-not-a-ring), here with its
caller. `Ai_Update` calls it with `count = 3` from `racer+0x248` and
`ai+0x60`: the three lookahead points the steering reads follow the chosen
branch before the craft reaches it. Confidence 80: read whole, one caller.

## `Ai_Rand` and `Ai_RandUnit`

`0x08852318` is a bare `jal 0x089731c4` (`rand`) and return. `0x08852334` calls
it and multiplies by `0x30000000` (`2^-31`): a unit draw in `[0, 1)`.
`Ai_Construct` uses `Ai_RandUnit` for four per-craft constants
(`ai+0x1a0`/`+0x1a8` times `100.0`, `ai+0x1a4`/`+0x1ac` as
`(u * 0.5 + 1.0) * 0.2`). Confidence 90: three instructions each.

## Other titles

Recorded per the repository rule that a 2048 finding is checked against Omega
and the reverse; HD is checked because Omega's lineage runs through it.

| Title | Binary, address | Status |
| --- | --- | --- |
| **Wipeout 2048** (Vita, v1.04) | `Ai_ChooseBranch` `0x8119ae90`, `Ai_Construct` `0x81198708` - see [the 2048 page](../vita-2048-eu-v104/ai-branch-choice.md) | **checked, applies, with additions.** Same three-state machine (`ai+0x134` state, `+0x138` path, `+0x13c` excluded, initialised `-1`), same `rand() & 0x100` coin on junction `+0x08`/`+0x0c`. Two additions: an authored per-circuit override after the coin, and a different re-commit. |
| **Wipeout HD/Fury** (PS3) | `FUN_000fe818`, `0x000fe8a8`-`0x000fe8d8` | **checked, applies.** `lwz r0,0x10(r27)` (exit junction), `lwz r0,0xc(r30)` (alternate, zero test), `bl 0x006762f8` (`rand`), `rlwinm r3,r3,0,23,23` (bit 8), then `lwz r29,0x8(r30)` (primary). It is followed by a mode check (`lwz r0,0xe0(r26)`, `cmpwi r0,0xd`) not read further. |
| **Omega Collection** (PS4) | `FUN_012c0480`, `0x012c345a`-`0x012c3494` | **checked, applies.** `movsxd rax,[r13+0xc]` (alternate) against `0x7fffffff`, `call 0x017a59f0` (`rand`), `test ah,1` (bit 8), else `movsxd rax,[r13+0x8]` (primary). State 2's score read 2026-12-11 ([the score is height](#the-score-is-height-not-distance-along-2026-12-11)). |

## What would raise these

- Done 2026-12-11 ([measured](#re-commits-on-05_track-measured-2026-12-11)):
  over 262 passages the coin split 139 primary to 123 alternate, and it was
  written on entry to the pre-fork path, right after the reset. Moved to 90. The
  rest of the way needs a second binary's live trace.
- `FUN_08854e7c` (the lateral target that runs before this) is read but not
  named: it chooses one of nine lateral lanes from a smoothed score and is a
  separate question from which branch.
