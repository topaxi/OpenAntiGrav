# The start gantry's clock: what drives HD's `GO` after the release

**2026-10-04, `hd-go-pulse` lane.** Binary `EBOOT.BIN` of `hdfury-ps3-eu-dec.iso`
(Ghidra `/hdfury/EBOOT-ps3-hdfury-eu.elf`), read on the GUI bridge. Static
reads only; matched against the 2026-10-04 RPCS3 capture in
[`start-gantry.md`](../../../rendering/start-gantry.md#hds-countdown-on-rpcs3-measured-2026-10-04).

**Answer.** The billboard's Edge curve is sampled at the gantry node's own
animation time. That time free-runs off a global clock, and the race manager's
per-frame update keeps it inside a window that depends on the player's lap,
resetting it to the window's start whenever it reads outside. Before the first
line crossing the window is **`[3.83, 5.25)` s**. On the release the time
(about 3.37 s, frame ~202, still the red board) is outside it, so it **jumps to
3.83 s (frame 229.8), where `GO` is already lit, and then loops every 86 ticks
at 60 Hz**. That is both mismatches the capture left open: `GO` bright on the
step frame, and the pulse phase. **Confidence 85** for the law (every link read
in the decompile and the disassembly, constants read as bit patterns, one
static identity argument below, no live watchpoint); the capture's three dark
centres agree with it to two ticks.

## The names

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x002c0d78` | `AnimNode_GetTime` | 85 |
| `0x002be978` | `MeshImporter_SetTime` | 85 |
| `0x002be9c0` | `MeshImporter_AdvanceTime` | 80 |
| `0x0005e948` | `RaceManager_Update` | 72 |
| `0x00055488` | `RaceManager_ResetGantryTime` | 78 |
| `0x00056368` | `RaceManager_SetPhase` | 75 |

## The chain, link by link

### 1. The curve time is the gantry node's `+0xc0`

`Billboard_UpdateAndRender` (`0x003a5f68`, [billboards.md](billboards.md)) passes
`Billboard_UpdateInstanceUvs` its clock in `f1`, and `f1` comes from
`bl 0x0067a6f8` at `0x003a61b0` with `r3 = slot+0xc` (`lwz r3,0xc(r31)` at
`0x003a61ac`). `0x0067a6f8` is a TOC stub to `0x002c0d78`:

```c
float AnimNode_GetTime(node) {
    if (node->type != MeshImporter)           // +8 vs *0x008b3988 = opd 0x00875228
        node = first descendant of that type;  // _opd_FUN_006b2108, depth-first
    return *(float *)(node + 0xc0);
}
```

It is `AnimNode_FindTransformValueField` (`0x002c11c8`, [plasma.md](plasma.md))
returning the float instead of its address. The type tag `*0x008b3988` is the
one `MeshImporter`'s constructor (`0x002bef90`) stores at `+8`, which also
zeroes `+0xc0` (`param_1[0x30] = 0`).

**The debug override is idle.** `0x003a61b8`-`0x003a61cc` compare the float at
`*(TOC-0x6438)` = `0x008c3570` against the TOC float at `0x008b6fa4`
(`0xbf800000`, -1.0; the function's TOC is `0x008bd3c4`, from its OPD at
`0x0088b740`). Only when they differ is the clock replaced by that global and
the tree reset (`0x003a6844`). `0x008c3570` is initialised to `0xbf800000`, so
in a normal race the branch is not taken. Its writer (through the TOC slot
`0x008b7da4`) was not read.

### 2. `+0xc0` accumulates a global clock; slot `+0x40` sets it

`MeshImporter`'s vtable is `0x00869fd0` (`*0x008b3944`). Two of its OPDs:

- slot `+0x14` (`0x00869fe4` -> OPD `0x008823a0`) = `0x002be9c0`,
  `MeshImporter_AdvanceTime`: `dt = clock+0x44 - node+0x15c`, where `clock` is
  `*(TOC+0x645c)` or, when that is null, `*(TOC+0x6460)`; then `node+0xc0 += dt`
  unless the pause byte `+0x140` is set (`0x002bea24`-`0x002bea2c`), and
  `node+0x15c = clock+0x44`. No fmod, no loop, no clamp: the time is
  unbounded. It then samples the node's own animated children
  (`_opd_FUN_002deb68`) when `+0xc0` changed.
- slot `+0x40` (`0x0086a010` -> OPD `0x00882398`) = `0x002be978`,
  `MeshImporter_SetTime`: `stfs f1,0xc0(r3)`, then re-stamps `+0x15c` from the
  same clock so the next advance starts from zero.

So `AnimNode_UpdateTransformTree` (`0x002c1b30`, plasma.md), which calls slot
`+0x40` on every anim-class node of a tree with `f1` in hand, **is a set-time on
this class**, not a keyframe evaluator: plasma.md's 2026-09-25 reading resolved
the slot through the wrong vtable. The consequence for that thread, recorded
here and not chased: Plasma's and the missile's `UV_offset`/`Shockwave_scalar`
are bound to the node's animation time.

`AnimCurve_EvaluateChannels` then takes `fmodf(time, 13.333)`
([billboards.md](billboards.md)); 5.25 s is far inside that period, so the
fmod never acts on the gantry.

### 3. The race manager holds the gantry's time in a window

`RaceManager_Update` (`0x0005e948`, OPD `0x008723f0`, TOC `0x008ad4d8`; called
by twelve per-mode update functions, adds its `f1` to several race timers)
runs the block at `0x0005ee20`-`0x0005f178` in race phases 2 to 4 (the
`subi r0,r11,0x2; cmplwi r0,0x2` at `0x0005eb94`, `r11 = this+0x1970`; phase 2
takes a short detour through `0x0005ee04` first). With one viewport it reads
`T = AnimNode_GetTime(*(this+0x1950)+0x40)` (`0x0005f138`-`0x0005f140`), finds
the player's ship and its lap counter `ship+0x7810` (`0x0005ef70`-`0x0005ef78`,
the field `endrace-loyalty.md` reads as `laps completed + 1`), and picks a
window by lap. The bounds are TOC floats, read as bit patterns:

| Condition (`lap = ship+0x7810`, `total = *(gamestate+0xc)`) | Window `[from, to)` s | TOC slots | Bits |
| --- | --- | --- | --- |
| `lap == 0` (before the first line crossing) | `[3.83, 5.25)` | `0x008a6a74`, `0x008a6a90` | `0x40751eb8`, `0x40a80000` |
| `lap == total - 1` | `[9.5, 9.9)` | `0x008a6a94`, `0x008a6a78` | `0x41180000`, `0x411e6666` |
| `lap == total`, or `total <= ship+0x7814 - 2` | `[12.35, 13.3)` | `0x008a6a7c`, `0x008a6a80` | `0x4145999a`, `0x4154cccd` |
| any other lap | `[6.017, 9.3)` | `0x008a6a8c`, `0x008a6a88` | `0x40c08b44`, `0x4114cccd` |

If `T < from` or `T >= to` it calls `AnimNode_UpdateTransformTree(from,
node)` (`0x0005f694`, `0x0005f6ac`, `0x0005f760`), i.e. `SetTime(from)`. The
`[12.35, 13.3)` branch also queues an announcer cue once per player
(`0x0005f0e0`, `Sound_QueueAnnouncerCue`), and its string `*0x008a6a84` =
`0x0077ce90` is **`FINAL_LAP`**: that branch is the final lap, so `lap` counts
the current lap from 1 and `lap == total - 1` is the lap before it. The `lap == 0` window also sets a second tree,
`*(*TOC-0x6c48)+0x2ac -> +0xa4`, to the same time (`0x00083a58`), not
identified. With split screen (`gamestate+0xe4 > 1`) each player keeps its own
float at `this+0x2dd0` instead of the shared node; not followed.

**Settled 2026-10-04, see [the lap windows, played](#the-lap-windows-played-2026-10-04-hd-gantry-laps-lane): the `FINAL LAP` board shows during `lap == total - 1` and the flag during `lap == total`, which is what a player sees approaching the line at the end of each. The text below is the earlier, unsettled reading.** On Pulse's
timeline 9.333 s is `Final_Lap`'s first key and 12.33 s the chequered state's
([start-gantry.md](../../../rendering/start-gantry.md)), but the `FINAL_LAP`
cue sits in the `[12.35, 13.3)` branch, one lap after the window that lands
near 9.333 s. HD's own asset timeline at those times was not walked for this
page. These windows are the triggers for the gantry's later states, which this
project still clips away (`oag_mesh::gantry::clip_to_panel`). Not wired: see
below.

### 4. `this+0x1950` is the billboard's own node

`RaceManager_Construct` (`0x0005d478`-`0x0005d488`) stores
`*(*(TOC-0x6bc0) + 0x20)` at `+0x1950`, `*(TOC-0x6bc0)` being `0x00ad73b4`, and
immediately calls `SetTime(0.0)` on its `+0x40` (`0x0005d4a0`-`0x0005d4b0`).
`Billboard_ConstructResource` (`0x0029a6a8`) registers itself at
`*0x008b2d70 + 4 + Num*4` = `0x00ad73b4 + Num*4` (decompile line
`*(puVar8 + param_4*4 + 4) = param_1`), stores the loaded `.vex` resource at its
own `+0x40` (`param_1[0x10]`), and calls `Billboard_LoadModelAndBind(Num, path,
this, this[0x10])` through `0x006791d8`, which stores that fourth argument at
`slot+0xc`. So `0x00ad73b4 + 0x20` is billboard `Num == 8`, the gantry, and the
node the race manager sets is the node `Billboard_UpdateAndRender` reads.
**Confidence 85 on the identity**, static only; a live read of both pointers
would make it 90+.

### 5. What zeroes it

`RaceManager_ResetGantryTime` (`0x00055488`) calls `SetTime(*0x008a6860)` on
the same node, and `*0x008a6860` is `0.0`. Its one direct caller is
`0x00043510` (a restart-shaped routine that reseeds and re-resolves a team
record), and it is also an OPD (`0x00872268`) in a vtable. When in the
countdown that runs was not traced; the countdown's own zero is read below.

### What zeroes it in the countdown (2026-11-27, `hd-zone-start`, confidence 85)

`RaceManager`'s phase-0 work, `0x0005e2d8`, dispatches on `this+0x1974` through
the five-entry table at `0x0005e3a4` (TOC slot `-0x6a80` -> `0x008a6a58`).
Sub-states 3 (`0x0005e5ec`) and 4 (`0x0005e56c`) both end the intro the same way:
`AnimNode_UpdateTransformTree(0.0, node)` on the node of `this+0x1950` (the
billboard slot 8 node of section 4; `bl 0x002c1b30` at `0x0005e638` and
`0x0005e5a8`, the float from TOC slot `-0x6c78` -> `0x008a6860`, `0.0`) and
`RaceManager_SetPhase(this, 1)` (`bl 0x00056368` at `0x0005e60c` and
`0x0005e5dc`). **So the gantry's time is 0 when the countdown starts.** The mode
updates reach it from their own phase 0: `SPZone_Update`'s table (`0x0007679c`,
case 0 -> `0x000767b0`, `bl 0x0005e2d8` at `0x000767bc`) and
`SPDetonator_Update`'s (`0x000681f4`, case 0 -> `0x000683d8`, `bl` at
`0x000683e4`).

**The countdown lasts 3.0 s.** `this+0x1958` is set to `4.0` (`lis r9,0x4080`,
`stw r9,0x1958` at `0x00056d98` and `0x0005d4e0`). `RaceManager_UpdateCountdown`
(`0x00057690`) computes `max(4.0 - this+0x1968, 0)`, floors it (`0x00425798`,
reached through the stub `0x00677078`) and truncates to an integer; the release
branch (`0x00057848`) is the one taken when that integer is 0, so the race is
released 3.0 s into phase 1. RPCS3's polled phase said the same (compare-page.md,
"The grab").

**Corroborated on one frame.** The Zone countdown pair's original was paused
2.433 s into phase 1. Ours' Zone board, swept a tick at a time, overlaps its
glyphs best where its own board time is 2.4 to 2.5 s (compare-page.md, "The
countdown frame").

Wired: HD's Zone and Detonator mode boards take frame 0 180 ticks before the
release (`oag_title::adverts::ModeGantry::assembly_ticks`, was 210).

### The circuit's own board (2026-11-27, `hd-go-board`)

**HD's `3 2 1 GO` board is zeroed on entering the countdown too, so its frame 0
is tick 93**, 180 before the release. The single race and time trial updates
reach the same phase-0 work `0x0005e2d8`: `0x00061560` (case 0 -> `0x00061748`,
`bl` at `0x00061750`) and `0x00070770` (case 0 -> `0x000709ac`, `bl` at
`0x000709b4`). They sit with `SPArcade_RaceManager.cpp` and
`SPTimeTrial_RaceManager.cpp` by address next to their `__FILE__` functions in
`ps3-toc.py map` (confidence 70 for the mode names; no live `GetMode`).

**Every caller, from the ELF** (a scan of `EBOOT.elf` for `bl 0x0005e2d8`): 19
sites, `0x00041184`, `0x000415c0`, `0x00060f74`, `0x00061750`, `0x00066c78`,
`0x000683e4`, `0x0006951c`, `0x00069718`, `0x0006a92c`, `0x0006aca0`,
`0x0006be68`, `0x0006e42c`, `0x00070434`, `0x000709b4`, `0x00072bac`,
`0x00073398`, `0x00075a2c`, `0x000767bc` and `0x0007d428`. Ghidra's xrefs list
11 of them. Of the other eight, `0x00061750`, `0x000683e4`, `0x000709b4` and
`0x000767bc` are the case bodies read above; `0x00069718`, `0x0006aca0`,
`0x0006e42c` and `0x00073398` are known only from their `bl` encoding. The sites
were not mapped to modes.

**Confidence 85 for the zeroing law** (the shared function, above) and **70 for
the names single race and time trial**. The value is applied to the circuit
board whatever the mode, on the reading that every mode's countdown goes through
that shared function (confidence 70).

Wired as HD `Title` data (`oag_title::adverts::Adverts::countdown_assembly_ticks`,
`Some(180)`), read by `oag_raceplay`'s `hd_clock`; the board is then kept in the
same windows as before. It replaces the start HD inherited from its asset's `GO`
edge (frame 203, tick 70).

**What changes on screen** (`oag-game --race --mode single_race`, Talon's
Junction, ticks 112 to 273):

| Tick | Before (frame 0 on 70) | Now (frame 0 on 93) |
| ---: | --- | --- |
| 112 | `3` fully up | red block entering from the left |
| 140 | `3` | `3` |
| 165 | `2` | `3` |
| 185 | `2` | `2` |
| 262 | red, `1` fading | red, `1` |
| 272 | **teal board, a faded `1`** | **red, `1`** |
| 273 | `GO` | `GO` |

The lit-white glyph changes on ticks 128 (`3`), 178 (`2`), 228 (`1`) and 273
(`GO`), pinned by
`start_gantry_clock_inherit_ground_truth.rs`. **The last countdown tick now
matches the 2026-10-04 RPCS3 capture**, where the red and the `1` leave in one
video frame as `GO` arrives
([start-gantry.md](../../../rendering/start-gantry.md#hds-countdown-on-rpcs3-measured-2026-10-04));
before, ours had turned teal by tick 272.

**One reading of that capture is not settled.** It puts the first `3` sliding in
at video frames 146 and 144 against steps at 223 and 224, which is tick 113 to
119. Ours' red block starts entering at about tick 106 and the white `3` is
first lit on 128; before, the `3` was fully up at 112. Which of the two the
capture's reader marked is not recorded and the video was not kept, so the `3`
neither confirms nor refutes the start tick. A re-capture that records the
node's time in phase 1 would.

Pictures after the release are unchanged: the free run reads 3.0 s on the
release (3.38 s before), both outside `[3.83, 5.25)`, so both jump to 3.83 s.
All 36 HD comparison pairs re-rendered pixel-identical to the previous build's.

**2048 and Omega: ported (2026-12-22).** Both play HD's
`321Go_StartFinish.vex` on their HD-lineage circuits, both executables' countdown
entries read as this one does, and their rows take `countdown_assembly_ticks: Some(180)`
([2048](../vita-2048-eu-v104/gantry-clock.md), [Omega](../ps4-omega-eu/gantry-clock.md)).

**2048 and Omega, the mode boards: ported (2026-12-22).** Both executables hold this law, and their
`ModeGantry` rows take 180 and the lap windows:
[2048](../vita-2048-eu-v104/gantry-clock.md), [Omega](../ps4-omega-eu/gantry-clock.md).

### The mode boards after the release (2026-11-27, `hd-zone-start`, confidence 85)

The windows of section 3 act on whatever node slot 8 holds. `SPZone_Update` calls
`RaceManager_Update` (`bl 0x0005e948` at `0x0007673c`) and so does
`SPDetonator_Update` (`0x00068160`), so their boards are windowed like `3 2 1 GO`:
`[3.83, 5.25)` from the release, then by lap. A Zone race has no lap count
(`total == 0`), so after the first crossing it is `[6.017, 9.3)`.

**Consistent with a live Zone race:** two RPCS3 captures on Vineta K Zone (2026-11-16)
recorded **6.628 s and 6.758 s** at lap clocks 40.868 and 40.999 s and scenery clocks
294.464 and 294.595 s. All three advance by the same 0.131 s, so a node in that race
runs in real time on neither the lap nor the scenery clock. The range itself is no
evidence: `rpcs3_hd_field.gantry_seconds` returns only values inside the windows, and it
identifies the node as the gantry's by that alone.

Wired for HD (`oag_title::adverts::ModeGantry::race_windows`). Ours: the countdown frame
is unchanged by it (pixel-identical), the release jumps the icon to its whole loop, and
the between-laps window plays the loop drawing itself.

`RaceManager_SetPhase` (`0x00056368`) stores `+0x1970` and clears the timers at
`+0x1968`/`+0x196c`/`+0x1974`; phases 0-4 dispatch through a jump table at
`*(TOC-0x6c00)` that was not walked. **That phase 2 starts on the release is
the capture, not the code**: the green step lands on the race clock's zero and
the craft's first movement, within one 30 fps frame (confidence 75).

## Against the capture

Under this law, release on tick 273, the time on tick `273 + k` is
`3.83 + (k mod 86) / 60`. The asset's own lit-white samples (the ground-truth
test's `lit_white`) are zero for `k` in 18-30, 59-67 and 104-116, centres +24,
+63, +110. The capture's dark centres, both boots: **+23, +61, +109**. The held
loop this replaces gave +50, +89, +129. Side by side at matched ticks:
Two strips, step A and pulses B (local
scratch, not committed).

One tick is soft: the window check runs in the race manager and the advance
in the node's own update, and their order inside a frame was not read. Either
order gives an 86-tick loop. They differ only in whether the reset frame
shows 3.83 or 3.83 + dt.

## The lap windows, played (2026-10-04, `hd-gantry-laps` lane)

### The selection, instruction by instruction (confidence 85)

From the disassembly of `RaceManager_Update` (`0x0005ef70`-`0x0005f178`),
`lap = ship+0x7810` (`addi r0,r11,0x6ff0; lwz r11,0x820(r9)`),
`total = *(0x00936fe8 + 0xc)` (the game state is a static object; TOC slot
`-0x6ce0` holds its address):

1. `lap == 0` -> `[3.83, 5.25)` (also sets the second tree through `0x00083a58`).
2. else `total - 1 == lap` (signed `cmpw`, so never for `total == 0`) -> `[9.5, 9.9)`.
3. else `lap == total`, or `ship+0x7814 - 2 >= total` (unsigned) -> at
   `0x0005f064`: `total == 0` goes to `[6.017, 9.3)`, otherwise `[12.35, 13.3)`
   and the once-per-player `FINAL_LAP` cue (`0x0005f0e0`, flag `this+0x2d32`).
4. else -> `[6.017, 9.3)`.

Every branch is the same test: `T < from || T >= to` -> `SetTime(from)`
(`0x0005f694`, `0x0005f6ac`, `0x0005f760`). The windows ascend, so the first
frame of a new window always resets: **each switch is an immediate jump to
the new window's start, then a loop of its length** (197, 24 and 57 ticks).

### The lap counter (confidence 75 for the mapping)

- **Read live** (RPCS3, Talon's Junction, craft parked behind the line after
  the release): `ship+0x7810 = 0`, `ship+0x7814 = 2`, `total = 3`, race
  phase 2. The ship constructor (`0x000ddd58`) stores exactly those
  (`param_1[0x1e04] = 0`, `param_1[0x1e05] = 2`).
- `+0x7814` reads as a crossing count from 2 (`0x0003dd90` compares against
  `+0x7814 - 1`; `0x0006d0d0` gates on `+0x7814 > 2`), so `+0x7814 - 2 >= total`
  is the finish. After the finish the flag window persists.
- **Not found: what writes `+0x7810`.** No `stw`/`std` names that offset
  outside the two constructors, and a GDB write of 1 is overwritten within a
  frame (the counter reads 0 again; a write to `+0x7814` sticks). So the
  counter is recomputed every frame from somewhere else. That it becomes 1
  on the first crossing rests on the constructor's 0, endrace's
  "laps completed = `+0x7810 - 1`" (`endrace-loyalty.md`) and the `FINAL_LAP`
  cue sitting on `lap == total`. Next: a `Z2` watch on `ship+0x7810` with the
  patched RPCS3 (`just build-rpcs3-watchpoints`, interpreter decoder).

This build maps it as `0` until `Standing::lap_start_tick` is set, then
`Standing::lap`; finished is `Standing::finish_tick` (`BoardWindow::of`).

### What each window shows, measured on the original (confidence 85)

`scripts/rpcs3-drive.py lapboard --window FROM,TO` boots HD on a private
RPCS3, walks the Campaign path into Talon's Junction, skips the fly-over
without thrust, and writes a later window's bounds over the lap-0 window's
TOC floats (`0x008a6a74`, `0x008a6a90`), so the original's own renderer plays
that window from the grid. Shots every 0.35 s (local scratch,
a scratch directory, not kept, sheets `sheet_w*.png`):

| Window | The original shows |
| --- | --- |
| `[6.017, 9.3)` | the `FX-350` logo and "FX-350 Official A-G Racing League" animating onto the teal board: the `fx350_nomip.gtf` draws (`polySurface151`-`157`) this project had stripped as never shown |
| `[9.5, 9.9)` | `FINAL LAP`, strobing lit, dim, dark |
| `[12.35, 13.3)` | a chequered flag across the whole panel, scrolling |

Nothing shows above or beside the board in any window: the raised `GO`
glyph and backdrop (+10 in y from 6.000 s) and the parked states stay
hidden. Ours draws, per frame, only what stands on the mount's panel in
both axes (`oag_mesh::gantry::panel::off_panel`, `PanelCull`); the
countdown keeps the set the loader always removed. Pinned by
`crates/raceplay/tests/start_gantry_hd_laps_ground_truth.rs`.

**One look-difference left:** our flag's checks read grey and white where the
original's are black and white. The flag is drawn in front of the backing
panel (z -3.9 against -6.15), so this is the board-shading gap in
`start-gantry.md`, not the window.

**Lead's question on the start tick:** not pinned this pass; nothing here
explains the backdrop turning green two ticks early in
the step-A strip (not kept).

## The lap-0 window live, parked and across the line (2026-11-27, `hd-gantry-weaponbox`)

**`GO` stays on the board until the player's first line crossing, whatever the
race clock.** Confidence 92: the static law above, and two RPCS3 boots of a
Talon's Junction Racebox Single Race (Feisar,
`scripts/rpcs3-hd-gantry-board.py`) reading `ship+0x7810` and the gantry node's
`+0xc0` in the same pause as each frame.

| | boot 1 | boot 2 |
| --- | --- | --- |
| lap clock of the parked samples, s | 4, 10, 18, 27, 40, 55 | 3, 7, 13, 21, 33, 40 |
| `ship+0x7810` at all of them | 0 | 0 |
| gantry time, s | 4.95, 5.10, 4.38, 4.62, 4.41, 4.80 | 3.96, 5.09, 3.85, 4.49, 4.89, 4.70 |
| after the craft crosses, `ship+0x7810` | 1 | 1 |
| gantry time after the crossing, s | 6.05, 6.20, 6.56 | 6.017, 6.07, 6.17 |

Every parked time is inside `[3.83, 5.25)`; the frames show `GO` bright, dim or
absent, the loop's own phases. Four more samples per boot with a Shield up
(lap clock up to 60 s) were inside it too. In boot 2 the counter read 1 on one
10 ms poll with the node still at 3.85 s and 6.017 s, the window's start, on a
later one: the race manager resets the time after the counter moves, and the
board changes while the gantry is still ahead of the craft. **It is the crossing
counter, not passing under the board.** This also closes the "live lap crossing"
open item and raises the counter mapping above from 75 to 90. In boot 1 the
parked craft was pushed forward by an opponent lapping it (55 s sample), short of
the line, with the counter still 0.

## Open

- ~~The lap windows are not played.~~ Played since 2026-10-04 (above). Open
  from it: the writer of `ship+0x7810`.
- What calls `RaceManager_ResetGantryTime` during a countdown. The countdown's
  own zero is read above, so the start tick no longer depends on it.
- The first `3` against the capture ("The circuit's own board" above).
- The phase jump table at `*(TOC-0x6c00)`.

## The circuit's material curves

**2026-12-27, `hd-obvious`.** A circuit material's own Edge curve (Anulpha Pass's chevrons and centre
lanes: `offset = fract(t / 3)`) does **not** run on a node's animation time. `Scene_CullAndSortViewChunks`
(`0x0040aba0`, [visibility.md](visibility.md)) ends in a loop over the circuit model's material table
(`+0x2c` count, `+0x30` array) that calls `AnimCurve_EvaluateChannels` (`bl` at `0x0040aff8`) for every
record with a curve (`record+0x20 -> +0xc`), all at one clock:

```text
dVar55 = *(float *)(**(TOC - 0x501c) + 0xc4)
```

The function's descriptor (`EBOOT.elf` file offset `0x87cad8`) gives TOC `0x008bd3c4`, so the slot is
`0x008b83a8`, which holds `0x00936fd4`: `Render_FrameContextPtr_q`, whose `+0xc4` is the boot clock the
circuit programs' `time` and the engine flame read ([engine-flare.md](engine-flare.md), "The flame's clock
at a pair's grab"). The evaluator then takes `fmodf` by the clip's duration. **Confidence 92**: the code
above, and two capture sessions agree with it. With the curves on that clock all twelve Anulpha tour
places keep or improve their rmse; the gap between the frame clock and the scenery clock modulo 3 s is
0.44 s in one session and 2.68 s in the other, so one constant could not have matched both.

On `anulpha-pass-reverse/lap-17` a pin of `flame_clock_s - 0.05` to `- 0.075` s fits the band's edge better
than the usual `- 0.025` (rmse 0.086 and 0.085 against 0.094). The loop runs after the view's chunk
submission, so a curve's value may reach the picture a frame later than `time`; that order was not
followed through the SPU jobs and the pin is unchanged. No race shows the difference.

**One pinned place scores worse, and it is the pin.** `the-amphiseum/lap-83`'s hologram glass goes from rmse 0.061
to 0.068 at the usual pin of `- 0.025` s. Its wide streaks now stand where the original's do, but its
one-pixel scan lines scroll fast enough to be out of phase; at the recorded clock itself the place is
0.052. The pin is a fit of the flame's phase and stays as it is.
