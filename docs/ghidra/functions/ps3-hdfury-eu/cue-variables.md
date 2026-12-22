# HD's cue variables, the rest of the grain opcodes, and the race-cue audit

2026-11-15, lane `hd-sound-audit`. Wipeout HD/Fury EU (`BCES-00664`, `hdfury-ps3-eu-dec.iso`),
Ghidra program `/hdfury/EBOOT-ps3-hdfury-eu.elf`, RPCS3 for the live half. The question
was: HD's sound is wrong in places where Pure and Pulse sound right, `SPEEDUPPAD`
first. The dispatch table, the pitch chain and the tick are on [sound.md](sound.md); this page
adds what a cue's command list **reads** while it runs.

## Bottom line

1. **Most of HD's race cues are not one sound or a set of takes. They are a list that keys several
   voices and chooses between authored versions with four *cue variables* the caller supplies.**
   Variable 2 is the **listener's perspective** (0 inside the craft or an unplaced cue, 1 the
   player's craft from outside, 2 another craft), variable 0 is a **severity or state**, variable 1
   the **surface** of a collision. Confidence 88 (handlers read, the writer read, live values).
2. **This engine walks an HD race cue with Pulse's operand layout and no variables, so the walk
   stops at the first guard and the cue falls back to a flat pick of one waveform.** 31 of the 37
   `weapons.bnk` cues it plays, plus `.COLLISIONS` and `~magstrip01`, are played as one waveform
   out of everything the list can reach. Confidence 95 (the loader's own report, below).
3. **`SPEEDUPPAD` is the plainest case**: the original keys three voices (a body, then a whoosh
   behind-left and behind-right 42 ms apart, detuned together by up to two semitones); this
   engine plays one of the three at random, centred and undetuned. That is the "sometimes
   doesn't sound correct": three different wrong sounds, one of them the body alone.

**Wired, 2026-11-15, lane `hd-cue-walk`**: see [Wired](#wired). Rows 1, 3 and 4 of the audit below play
their lists now, row 7's bend and row 8's rear half for the race cues; the "this engine" paragraphs describe the engine
before that change.

## Names

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x00625d50` | function | `Scream_DoGrainRandomBend` | 88 |
| `0x006242b0` | function | `Scream_DoGrainSetBend` | 82 |
| `0x00623530` | function | `Scream_DoGrainSetVar` | 82 |
| `0x00623580` | function | `Scream_DoGrainIncVar` | 82 |
| `0x00625ad8` | function | `Scream_DoGrainGotoRandom` | 82 |
| `0x00623c88` | function | `Scream_DoGrainWaitVoices` | 78 |
| `0x00626318` | function | `Scream_DoGrainKeyOff` | 60 |
| `0x00625820` | function | `Scream_DoGrainLoopBack` | 85 |
| `0x006234d0` | function | `Scream_DoGrainStop` | 80 |
| `0x00623830` | function | `Scream_DoGrainEnd` | 85 |
| `0x006265d0` | function | `Scream_DoGrainModulator` | 90 |
| `0x006285f0` | function | `Scream_LfoStart` | 88 |
| `0x006280c0` | function | `Scream_LfoCalcRange` | 90 |
| `0x006281e0` | function | `Scream_LfoApply` | 90 |
| `0x00628420` | function | `Scream_LfoTick` | 88 |
| `0x00627eb8` | function | `Scream_LfoSample` | 88 |
| `0x00627d28` | function | `Scream_LfoShapeCosine` | 90 |
| `0x00628500` | function | `Scream_LfoShapeRandom` | 85 |
| `0x00628040` | function | `Scream_LfoLink` | 82 |
| `0x00627f58` | function | `Scream_LfoUnlink` | 82 |
| `0x0091e2d0` | data | `g_ScreamLfoCosineTable` | 90 |
| `0x0091e6d4` | data | `g_ScreamLfoPeriod` | 88 |
| `0x00624418` | function | `Scream_SetCueParameter` | 90 |
| `0x0062c2d0` | function | `Scream_StopSound` | 80 |
| `0x00626350` | function | `Scream_StopHandlerSound` | 88 |
| `0x00623428` | function | `Scream_FindStopMarker` | 90 |
| `0x002fea88` | function | `SoundEmitterCue_Stop` | 85 |
| `0x002fd528` | function | `SoundEmitter_Release` | 78 |
| `0x00087fa8` | function | `HudSight_UpdateTone` | 80 |
| `0x0029fd00` | function | `SpeedupPad_PlayCue` | 82 |
| `0x000cff78` | function | `Craft_PlayPlayerCue` | 78 |
| `0x002fc940` | function | `SoundEmitter_Init` | 80 |
| `0x002fcc20` | function | `SoundEmitter_PlayCue` | 80 |
| `0x002fcd70` | function | `SoundEmitter_Update` | 78 |
| `0x002fee20` | function | `SoundEmitterCue_Init` | 80 |
| `0x002fdc00` | function | `SoundEmitterCue_Update` | 80 |

The opcode handlers are reached from the dispatch table at `0x00927614` (OPD word, then code
word), all with TOC `0x008bd3c4`. None of the readings below rests on a TOC-relative string. The
game-side functions (`0x0029fd00` to `0x002fee20`) carry TOC `0x008ad4d8`.
`Scream_DoGrainKeyOff` is below 70: the name leans on 2048's `0x29` being a key-off. Its callee
`0x0062fd98` was read on 2026-11-27 (it keys off the voices of a mask), see
[Held cues the game starts and stops](#held-cues-the-game-starts-and-stops).

## The operand bytes sit one place over from Pulse's

A command is 8 bytes. On HD (big-endian) the opcode is memory byte 0 and the three operand bytes
follow it: `[op, a, b, c]`. Every HD handler reads `a` as `lbz 1(r5)`. On Pulse (little-endian) the
opcode is memory byte 3 and the operands come first, `[a, b, c, op]`. Read as one 32-bit word in
the bank's own byte order, **`a` is `word & 0xff` on Pulse and `(word >> 16) & 0xff` on HD**, and
`c` is the reverse. A handler that takes the whole 24-bit operand (a key-on's descriptor offset, a
child record, `0x1a`'s range) reads the same on both; a handler that takes a byte does not.

`oag_formats::sblk::timeline` reads bytes Pulse's way except where a caller opted in:

| Opcode | HD handler reads | `timeline.rs` reads on HD | Effect |
| --- | --- | --- | --- |
| `0x19` alternate | count `a`, stride `b`, last pick cached in `c` (`Scream_DoGrainAlternate`) | count `word & 0xff` = `c`, unless `WalkModel::hd_alternates`, which only the front end sets (`crates/sound/src/sfx/layers.rs:179`) | a race cue's group reads as zero alternates: unread, flat pick |
| `0x1b` random bend | percent `a` (`Scream_DoGrainRandomBend`) | `word & 0xff` = `c` = 0 (`crates/formats/src/sblk/timeline.rs:401`) | **every HD bend is read as 0 %**, also on cues that play as a timeline |
| `0x22` guard | variable `a`, mode `b`, threshold `c` (`Scream_DoGrainGuard`, sound.md) | variable `c`, threshold `a` (`guard_skips`, `timeline.rs:222`), and only under `WalkModel::globals` | latent: no HD cue walked with `globals` meets a guard today |
| `0x23`/`0x24` marker, goto | id `a` | `(word >> 16) & 0xff` = `a` | right |

## The opcodes read this pass

Every opcode HD's 50 bank files use is now read: `01 04 05 08 14 15 16 18 19 1a 1b 1c 1e 20 22 23 24
25 26 29 2b` (census of all 1,963 cues). The ones not on [sound.md](sound.md):

| Opcode | Function | What it does | Evidence |
| --- | --- | --- | --- |
| `0x1b` | `Scream_DoGrainRandomBend` | `Scream_SetVoiceBend(handler, (r - 0x8000) * (s8)a / 100)`, `r` a 16-bit draw rescaled to `0..0xffff`. The bend is the **handler's**: it reaches every voice keyed after it and the ones already sounding, each through its own descriptor's bend range (`+0x08` down, `+0x09` up, semitones) | decompile; same algorithm as Pulse's `Scream_OpRandomBend` |
| `0x1c` | `Scream_DoGrainSetBend` | a **fixed** bend: `a < 0` gives `a << 8`, else `a * 0x7fff / 0x7f`, handed to `Scream_SetVoiceBend` | decompile |
| `0x1e` | `Scream_DoGrainSetVar` | `var[a] = b` (`handler + 0xa4 + a`); `a < 0` writes the global table `*0x008c0038` at `~a` | decompile |
| `0x20` | `Scream_DoGrainIncVar` | `var[a] += 1`, clamped at `0x7f`; `a < 0` the global | decompile |
| `0x25` | `Scream_DoGrainGotoRandom` | goto the marker whose id is `a + rand16 % (b - a + 1)`; the same depth guard of 8 as `0x24` | decompile |
| `0x26` | `Scream_DoGrainWaitVoices` | while the handler still has voices (`0x0062ea50`) or flag `0x10` of `+0x22` is set: return 1 and step the program counter back, so the command runs again a tick later. **Waits for the cue's voices to end** | decompile |
| `0x29` | `Scream_DoGrainKeyOff` | `0x0062fd98(handler + 0x24, 0)`; callee unread | decompile, name from 2048 |
| `0x16` | `Scream_DoGrainLoopBack` | scan back for the nearest `0x15`, resume there; the second run inside one tick returns 1 (flag `0x40` of `+0x22`, cleared by `Scream_TickCommandList`); no `0x15` is an error | decompile; Pulse's `Scream_OpLoopBack` reads the same |
| `0x18` | `Scream_DoGrainStop` | returns `-1`: `Scream_StepCommandList` returns 1 and the caller stops the handler | two instructions |
| `0x2b` | `Scream_DoGrainEnd` | program counter = command count - 1, so the next step runs off the end | decompile; as Pulse |
| `0x04` | `Scream_DoGrainModulator` | starts one of the handler's four low-frequency modulators from a 16-byte record; see [Modulators](#modulators-0x04) | decompile |
| `0x1a` | `0x00625e38` (not named here) | `rand16 % (operand24 + 1)` extra ticks before the next command | decompile |

`Scream_StepCommandList` (`0x00625218`) carries the alternate bookkeeping as Pulse's does: after
the chosen block's `stride` commands it adds the skip stored at `+0xac`. A second `0x19` while one
is open is an error that stops the handler.

## Where the four variables come from

The SBlk start routine `0x00626e78(bank, index, volume, pan, request)` copies request bytes
`+0x0c..+0x0f` into `handler + 0xa4..+0xa7` when request flag `0x20` is set, and zeroes them when it
is not. `Scream_DoGrainPlayChild` (`0x006274b0`) copies the parent's four bytes into the child's
request (`lbz 0xa4..0xa7(r31)`, `stb 0x80..0x83(r1)`), so **a child cue sees its parent's
variables**. Two game-side paths fill the request:

- **Unplaced cues**: `Sound_PlayBankCue` (`0x002ffa58`) sets flag `0x20` only when its eighth
  argument (`r10`, a pointer to four bytes) is non-null. A ninth, stack argument is a block of
  **eight floats** copied to request `+0x28` with flags `0x3000` (and from there to
  `handler + 0x48`).
- **Placed cues**: `SoundEmitter_PlayCue` (`0x002fcc20`) allocates a 0x70-byte record,
  `SoundEmitterCue_Init` (`0x002fee20`) fills it (four variable ints at `+0x38..+0x44`, all `-1`;
  eight floats at `+0x18`, float 2 set to `1.0`), and `SoundEmitter_Update` (`0x002fcd70`) runs
  `SoundEmitterCue_Update` (`0x002fdc00`) on every record of the emitter each frame with the
  **emitter's** own four ints (`emitter + 0x90..+0x9c`). A value of zero or more is copied into
  the record and, when the sound is started, into the request with flag `0x20`.
  `SoundEmitter_Init` (`0x002fc940`) writes `-1` to all four and `200.0` to the radius at `+0x38`.

**Variable 2 is written by `Ship_UpdateEngineCrossfade` (`0x000d5968`, [xfade.md](xfade.md))**: at
`0x000d5a44` it stores `craft + 0x5f14` into `emitter + 0x98`, the emitter being `craft + 0x5ee0`.
`craft + 0x5f14` is set in the same function: `2` (`0x000d5a28`, `0x000d5eb4`, `0x000d5fe4`) for a
craft whose role word (`craft + 0x628c`) is not zero or that the camera object does not target;
for the player's craft `0` (`0x000d60b0`) when `craft + 0x5f42` is set (the cockpit view,
[absorb-feedback.md](absorb-feedback.md)) and `1` (`0x000d5ed0`) when it is not. The branches
around the camera object (`0x000d5ff8`, a mode mask of `0x8c1`) were not followed to the end.

### Measured live

`scripts/rpcs3-hd-cue-handlers.py` polls the live handler list (`*(*(0x008c00fc) + 0x24)`, next at
`+0x70`) about 150 times a second through the emulator's memory, with no breakpoint, and logs each
new handler's cue, variables and float block. Three race captures on two save states (Talon's
Junction, Venom, single race, chase camera, RPCS3 recompiler): 200 s of racing (1,659 handlers)
and two sweeps that armed pickup states 0 to 10 on the player and fired each (1,632 and 2,150
handlers; weapons fired in the second only, the first state had them off). A fourth, 40 s
(1,146 handlers), ran after a race had ended with the player's craft on autopilot.
A breakpoint on the start routine was tried first and abandoned: the engine layers restart so
often that the game advanced 46 sound ticks in 240 s.

| Cue (bank) | Variables seen `[v0, v1, v2, v3]` | Reading |
| --- | --- | --- |
| `SPEEDUPPAD` (weapons), player's own | `[0,0,0,0]`, volume word 1024, float 2 = 1.0: 27 of 27 in the three race captures | unplaced, perspective 0 |
| `SPEEDUPPAD`, other craft | `[0,0,2,0]` and `[1,0,2,0]`, attenuated: 194 of 194 | perspective 2 |
| `SPEEDUPPAD`, after the race ended | `[_,0,2,0]` 41, and `[0,0,1,0]`, `[1,0,1,0]` 4 (no unplaced start) | the player's craft is an emitter at perspective 1 |
| `TURBO` | player `[0,0,0,0]` full volume; others `[0,0,2,0]`, `[2,0,2,0]`, `[1,1,2,0]` | as the pad |
| `c_Burst`, `c_CrackLoopL/R`, `c_ElecArcA/B` (children of `.COLLSHIELD`, shiphd) | `[0,0,1,0]` every time | the player's craft, from outside |
| `c_BurstC`, `c_CrackLoopC`, `c_ElecArcC/D` | `[0,0,2,0]` every time | another craft: the mono versions |
| `c_GShipShipS` / `M` / `L` (children of `.GRIND`) | `[0,..]` / `[1,..]` / `[2,..]`, 56 / 8 / 12 | variable 0 is the severity |
| `c_CShipShipM` / `c_CShipShipL` (children of `.COLLISIONS`) | `[0,..]` / `[1,..]` | the same, on the table below |
| `MINELAUNCH`, `QUAKELAUNCH`, `~SHIELD`, `LEACH` fired by the player | `[0,0,1,0]` | the firing craft's emitter |
| `CANNON` fired by others | `[0,0,2,0]`, `[1,0,2,0]` | perspective 2 |
| `ROCKET`, `~ROCKETTVL`, `MISSILE`, `~MISSILETVL`, `PLASMA`, `~PLASMATVL`, every explosion cue | `[0,0,0,0]`, attenuated | a projectile's own emitter sets no variable |
| speech, results and `MESSAGE` cues | `[0,0,0,0]`, float block all zero | no block supplied |

Variable 0 also reads `1` on some craft cues with no severity (`[1,0,2,0]` on a pad): what sets it
there is not read. Confidence 88 for variable 2, 92 for variable 0 and 90 for variable 1 on the collision family
(below), 60 for "variable 0 is otherwise unused".

### The collision family, which closes sound.md's open item

sound.md left open "which `var_ref` means severity and which ship-versus-wall" and expected the
global table. It is neither global. `.COLLISIONS` (shiphd.bnk cue 50) is
`22 01 01 00 / 08 c_CShipShip / 22 01 01 01 / 08 c_CShipWall`: **variable 1 == 0 branches to the
ship-ship cue, variable 1 == 1 to the ship-wall cue**. `c_CShipShip`, `c_CShipWall` and
`c_GShipShip` each open with `22 00 01 00 / 24 00 / 22 00 01 01 / 24 01 / 24 02`: **variable 0
== 0 runs the block at marker 0, == 1 the block at marker 1, anything else the block at marker
2**, and each block plays one child:

| Parent | variable 0 = 0 | = 1 | otherwise |
| --- | --- | --- | --- |
| `c_CShipWall` (cue 55) | `c_CShipWallS` | `c_CShipWallM` | `c_CShipWallL` |
| `c_GShipShip` (cue 41) | `c_GShipShipS` | `c_GShipShipM` | `c_GShipShipL` |
| `c_CShipShip` (cue 51) | `c_CShipShipM` | `c_CShipShipL` | `c_CShipShipL` |
| `.COLLSHIELD` (cue 60) | `c_GS_Small` + `c_CS_Small` | `c_GS_Medium` + `c_CS_Medium` | the `Large` pair |

`c_CShipShip` does name `c_CShipShipS`, in a command that sits between block 0's closing goto and
marker 1 (command 749), where nothing reaches it: **a ship-to-ship hit never plays the small
set**. `.GRIND` (cue 40) has `.COLLISIONS`' shape over `c_GShipShip`. Live, the child that
started matched this table on **149 of 149** starts over the four captures: `c_GShipShipS`/`M`/`L`
56/8/12 with variable 0 at 0/1/2; `c_CShipShipM` 21 at 0, `c_CShipShipL` 17 at 1 and 4 at 2, and
no `c_CShipShipS` at all; `c_CShipWallS`/`M`/`L` 1/3/2; the shield's `Small`/`Medium`/`Large`
children 20/4/1. Confidence 92.

`.COLLISIONS` never shows by that name in a capture: opcode `0x08` replaces the handler's cue, so
the poll sees `c_CShipShip`. Two more top-level cues start beside it and this engine has neither:
`.COLLSHIELD` (cue 60, 12 starts) and `.GRINDSHIELD` (cue 61), the shield's crackle, each a
three-way switch on variable 0 over children that themselves switch on variable 2.

## `SPEEDUPPAD`

`weapons.bnk` cue 48, 23 commands, cue volume 120. Bytes as stored (`DATA00` and `DATA01` carry the
same 5,073,952-byte file; the race's live bank has 73 cues, 867 commands and 170 waveforms, which
is `weapons.bnk` and not `weapons_zone.bnk`'s 167):

```text
01 00 b3 20  d0     key-on A   -74/66 (22,020 Hz, 1.094 s), angle 0, bend range 0/0
1b 64 00 00  d0     random bend, 100 %
22 02 01 00  d0     unless var2 == 0, skip the next command
24 00 00 00  d0     goto marker 0
22 02 01 01  d0     unless var2 == 1 ...
24 01 00 00  d0     goto marker 1
22 02 01 02  d0     unless var2 == 2 ...
24 02 00 00  d0     goto marker 2
24 63 00 00  d0     goto marker 0x63 (the end)
23 00               marker 0
01 00 b3 c4  d0     key-on B   -62/66 (44,051 Hz, 2.142 s), angle 220, bend range 2/2
01 00 b4 68  d10    key-on C   same length, another waveform, angle 140, bend 2/2, 10 ticks on
24 63
23 01               marker 1:  B at angle 0, C at angle 0 10 ticks on
24 63
23 02               marker 2
19 02 01 00         one of the next two (HD layout: count 2, stride 1)
01 ...       d0     B at angle 0
01 ...       d5     C at angle 0, 5 ticks on
24 63
23 63
```

| Variable 2 | What plays |
| --- | --- |
| 0 | A centred, B behind-left (220 degrees) at tick 0, C behind-right (140 degrees) at tick 10 (41.7 ms); B and C share one bend draw of up to +/-2 semitones |
| 1 | A, B and C all centred on the emitter, C 10 ticks late, same bend |
| 2 | A and **one** of B (tick 0) or C (tick 5), never the previous pick |
| 3 or more | A alone |

**The call site.** `SpeedupPad_PlayCue` (`0x0029fd00`) is the only code that references the string
(`0x0079bd50`, TOC slot `0x008b2f3c`, loads at `0x0029fde4` and `0x0029fe40`). For the player
(role word `craft + 0x628c == 0`, and a two-condition test on two globals this page did not
identify does not divert it) it builds eight zeroed
floats, sets float 2 (`0x003045d8` returns 2) to `1.0` and float 0 (`0x003045c8` returns 0) to
`1.0` or `0.0` by a bit test (`0x000a32e0` on the byte `*(craft + 0x782c) + 0x60`), and calls
`Craft_PlayPlayerCue(craft, bank, "SPEEDUPPAD", 0x400, 0, -1, 0, floats)` (`0x000cff78`), which
calls `Sound_PlayBankCue` with **`r10 = 0`** (`li r9,0` at `0x0029fdf8` becomes `r10` at
`0x000d0080`) and the floats on the stack. No variable block: all four read 0, the rear pair. For
any other craft it calls `SoundEmitter_PlayCue(craft + 0x5ee0, bank, 0, "SPEEDUPPAD", ...)`, and
the emitter's variable 2 is 2. Both are what the capture shows (table above). Confidence 92: bank
bytes, the call site's two branches and 221 live starts agree.

**This engine** (`crates/sound/src/sfx/cue.rs:120`, `:195`; `banks.rs:567` `voices`, `:631`
`pick`): the walk meets `0x1b` after a key-on and `0x22` with no variables, reports both unread,
and `layers::timelines` returns `None` (`layers.rs:187`). The loader's line is
`sfx: SPEEDUPPAD -> 7 waveform(s) from Data\Sound\weapons.bnk` with no timeline. `pick` then draws
one of the seven key-ons uniformly, never the previous: A with weight 1, B with 3, C with 3. One
voice, centred, undetuned.

## The audit

**Method.** Every cue `crates/sound/src/sfx/cue.rs` names for HD was run two ways. *Original*: the
list interpreted with the handlers above (HD operand bytes, alternates, gotos, random gotos,
loops, wait-voices, children inheriting variables and bend), 400 seeded draws per cue, with the
variables at zero and again with each variable at 1, 2 and 3. *Ours*: the same decision
`banks.rs` `load_cue` and `layers.rs` `timelines` make (`cue_timelines_modelled` under the walk
model the loader builds, then the flat, incomplete and rear-angle tests), checked against the
loader's own report from `oag-game <iso> --race --dry-run` with `RUST_LOG=debug`. "Voices" below is
key-ons per play at variables zero; "of N" is how many waveforms our flat pick draws from.

**Matches** (our timeline keys the original's voices at the original's angles): `MESSAGE`, `PLASMA`, `LEACH`, `LEACHFAIL`,
`~ROCKETTVL`, `shieldactive`, `autopilot_eng`, `disengaging`, `PERFECT_LAP`, `NEW_LAP_REC`,
`ready`, `go` and `HBEAT` in `speech.bnk`, `speech_elim.bnk` and `speech_zone.bnk`, the nine
`speech_results.bnk` lines, `navLeft`, `navRight`, `accept_fury`, `reject_fury`.

**Mismatches, ranked by what a player hears.** Impact is an estimate (how often the cue plays
times how wrong it is), not a measurement.

| # | Cue(s), bank | The original | Ours | Conf | Impact |
| ---: | --- | --- | --- | ---: | --- |
| 1 | `SPEEDUPPAD`, weapons | 3 voices, section above | 1 of 7 (3 distinct), `banks.rs:631` | 92 | high: every pad, three different wrong sounds |
| 2 | `.COLLISIONS`, shiphd | variable 1 picks ship or wall, variable 0 picks the severity child (wall S/M/L, ship M/L/L), then 3 to 6 voices over 4 ticks, 100 % bend of +/-1 | 1 of 112 (34 distinct), a heavy hit for a graze (`banks.rs:797` says so) | 90 | high: every contact |
| 3 | `ROCKEXPLWALL`, `ROCKEXPLSHIP`, `MISSILEEXPWALL`, `MISSILEEXPSHIP`, `SHURIKENEXPL`, `QUAKEHIT`, `PLASMAHITSHIP`, `REPULSORHIT`, `SHURIKENHIT`, `CANNONEXPLWALL`, `CANNONEXPLSHIP` | layered explosions: 2 to 17 voices (`ROCKEXPLSHIP` 10, `SHURIKENEXPL` 17, `REPULSORHIT` 12, `PLASMAHITSHIP` 8 over 215 ticks), children picked by `0x19` and `0x25`, hard left/right pairs at 90/270, 100 % bends | 1 of 8 to 41: one layer of the explosion | 85 | high: every hit sounds thin or like the wrong part |
| 4 | `ROCKET`, `MISSILE`, `CANNON`, `MINELAUNCH`, `TURBO`, `SHURIKEN`, `LEACHENERGY`, `ABSORB`, `REPULSOR` | `ROCKET`: one of 10 takes as a **left/right pair** (90/270, or both on the emitter); `CANNON` 3 voices; `MISSILE` 4; `MINELAUNCH` 8 over 95 ticks; `TURBO` 6 over 90 ticks with a 10 % bend; `ABSORB` a +/-30 degree pair 10 ticks apart plus one of four tails; `REPULSOR` 8 over 210 ticks | 1 of 4 to 88: half a stereo pair, or one stage of a sequence | 85 | high for the weapons fired often |
| 5 | `~SHIELD`, `~AUTOPILOT`, `~BLOWUP`, `~ROCKLOCK`, `~PLASMATVL`, `~MISSILETVL`, `~SHURIKENTRAVEL`, `~QUAKETRAVEL`, `~LEACHATTACH`, `~magstrip01` | held lists: `~SHIELD` three loops (90, 270, 330 degrees) under two `0x04` modulators; `~AUTOPILOT` three one-shots, a looping pair and a random blip every 22 ticks; `~BLOWUP` a pair and a hit re-keyed every 45 ticks; `~ROCKLOCK` a left/right beep pair every 53 ticks with a fixed bend chosen by variable 0; the travel cues a loop plus a tick every 33 ticks | one waveform, looped or not: `~SHIELD` 1 of 8 including versions the list does not play at that perspective; the repeating program is PSP-only (`layers.rs:382`), `~ROCKLOCK` is `pick_at` over two key-ons of one waveform (`sfx.rs:462`) | 82 | high while held |
| 6 | cues the original starts and this engine has no cue for | `.COLLSHIELD`, `.GRINDSHIELD`, `.GRIND` (shiphd); `WEAPONPICKUP`, `MINERADAR`, `~BOMBRADAR`, `BOMBLAUNCH`, `BOMBEXPL`, `MINEEXPL` (both wired for a Detonator race alone, 2026-11-22: `Cue::BombExplosion`, `Cue::MineExplosion`, [detonator-cannon.md](detonator-cannon.md); an ordinary race's mines and bombs stay silent), `~SHIP_ONFIRE` (weapons); `CANNON_VO`, `mines` (speech, a weapon's name spoken); `FINAL_LAP`, `RACE_COMPLETE` (speech_results) | silence | 80 that they play, triggers unread | medium to high: the shield crackle and the pickup are constant |
| 7 | `PLASMAHITWALL`, `QUAKELAUNCH`, `accept`, `reject` | a 100 % (10 % on the menu cues) random bend through ranges of 1 to 5 semitones | timeline plays, bend read as 0 % (`timeline.rs:401`) | 90 | low to medium: every repeat is identical |
| 8 | angles the pan law rejects: 9 cues carry a rear angle (120 to 240 degrees), 14 more a voice at exactly 90 | rear and side speakers; in stereo the pan law folds them | `pan_of_angle` has no rear half (`crates/audio/src/spatial.rs:561`), which is one more reason a cue goes flat (`layers.rs:209`) | 70 | low to medium once rows 1 to 5 land |
| 9 | `0x04` modulators on `~SHIELD`, `~MISSILETVL`, `~LEACHATTACH`, `~SHIP_DESTROYED` | an LFO per cue, [Modulators](#modulators-0x04) | ~~ignored~~ run since 2026-11-30 (`~magstrip01` has none; its list is `0x05` children) | 90 | low to medium |
| 10 | `cont_elim`, speech | a 200-tick wait, the line at +/-30 degrees 5 ticks apart, then `0x26` | flat: one centred voice at once (`0x26` unread) | 85 | low |
| 11 | ADSR | of the 330 key-on descriptors 28 audited `weapons.bnk` cues reach, 28 author a slow attack or a release (`a5ff/9fca`, `b4ff/9fce`, ...); 302 are `80ff/9fc0`, instant on and off | not applied; `0x006323a0` unread | 60 | low |
| 12 | `navUp`, `navDown`, frontend | one voice at 180 degrees | played centred, a recorded choice (`layers.rs:203`) | 85 | low |

Rows 1 to 5 are one fix: an HD walk model that reads the operand bytes HD's way and carries the
four variables, so these cues build timelines and repeating programs the way Pulse's already do.
For a cue this engine plays from the player's own seat the variables are `[0,0,0,0]` when the
original plays it unplaced (`SPEEDUPPAD`, `TURBO`) and `[_,_,1,_]` when it rides the player's
craft emitter in the chase view; another craft's are `[_,_,2,_]`.

## Not determined

- **Per cue, which of the two paths the original takes** (unplaced, or on the craft's emitter):
  measured for the cues in the live table only. `SoundEmitter_PlayCue`'s callers give the rest.
- **What the game computes a collision's severity and surface from.** The caller is
  `FUN_000d8bd0` (`0x000d8bd0`, not named, not read): it loads the `.COLLISIONS` string (TOC
  slot `0x008a8e34`) at `0x000d9038` and `0x000d924c` and stores a value to `emitter + 0x90`
  (variable 0) at `0x000d9014`. `.COLLSHIELD`, `.GRINDSHIELD` and `.GRIND` are the neighbouring
  strings (`0x00782080`, `0x007820a0`, `0x007820b0`). Its thresholds are the severity rule.
- **What sets variable 0 on a craft emitter outside a collision**, and variable 1 on `TURBO`
  (`[1,1,2,0]` once). Search for stores to `emitter + 0x90` and `+0x94`.
- **The eight floats** (request `+0x28`, `handler + 0x48`): float 2 is `1.0` on every race cue and
  zero on speech; float 0 is a ramp on emitter sounds (`SoundEmitterCue_Update` moves record
  `+0x14` toward a target each frame) and a bit test on the player's pad. The reader of
  `handler + 0x48` is not found; [audio-mix.md](audio-mix.md)'s group volumes are the likely
  consumer. Hypothesis, no score.
- ~~`0x04`'s targets and shapes~~: read, [Modulators](#modulators-0x04). **The ADSR
  mapping** (`0x006323a0`, descriptor `+0x0a`/`+0x0c`), and the two per-voice stages
  `0x006329e0` and `0x006326c8`: not read.
- **The triggers of row 6's cues.** `BOMBEXPL` is in [weapons.md](weapons.md)
  (`NormalBomb_Detonate`); the rest need their string references chased.
- **Zone, Detonator and Eliminator weapon banks**: `weapons_zone.bnk`, `weapons_det.bnk` and
  `weapons_nitro.bnk` each carry their own `SPEEDUPPAD` (same list). Which a mode loads is not
  read; this engine always reads `weapons.bnk`.
- **2048**: see [Lineage](#lineage).

## Wired

2026-11-15, lane `hd-cue-walk`. `WalkModel::cue_variables` (`crates/formats/src/sblk/timeline.rs`) walks a cue with the
table's operand bytes and four variables; `SequenceTick::walks_cue_variables` (the PS3 tick) selects it for the one-shot
hud, ship and weapons cues (`CueTables::walks_variables`; held cues and `~ENGINE` keep their waveform, except those that run as lists, below). Pulse, Pure and
2048 keep the walk they had.

- **Perspective** (`CueTables::variables(player)`): another craft's emitter 2; the player's craft 1 (chase view) where
  the cue rides it; 0 for the cues the original plays unplaced from the player's seat (`SPEEDUPPAD`, `TURBO`) and for a
  projectile's own emitter and everything it hits (`ROCKET`, `MISSILE`, `PLASMA`, the explosions), which the live table
  measured as `[0,0,0,0]`. `Banks` builds both seats' timelines and `voices_for` picks; both or neither. The cockpit
  view (0 in the original) is not read; `ABSORB`, `SHURIKEN` and the player's `CANNON` have no capture of their own. All
  **chosen**, the rest measured.
- **Severity and surface stay 0**, and `0x08` stays unwalked in the race model, so `.COLLISIONS` keeps its flat pick
  (severity's source, `FUN_000d8bd0`, is unread). The walk itself reaches `c_CShipWall`'s first block with `[0,1,0,0]`
  (unit test `collisions_ship_or_wall_follows_variable_one_*`).
- **Rear half of the pan law**: a grain at 90 to 270 degrees pans at `sin(angle)` (`pan_of_angle_folded`). Pulse's
  `Scream_PanVolumePair` rear branch reads the table at `a' - 180` with the pair swapped and one term negated; the two
  gains are then `pan_gains` at `sin(angle)` exactly (unit test), and the negation is a phase inversion dropped here
  (**chosen**). That law is read on Pulse's executable; HD's own pan table is not.
- **Combinations**: a cue's alternate groups are independent draws (`ROCKEXPLSHIP` seven groups, 46,080 combinations,
  `SHURIKENEXPL` seventeen). Past 64 the loader samples 64 timelines from a seed (`Bank::cue_timelines_sampled`) and a
  play picks one at random.
- **Ground truth** (Fury disc, `crates/raceplay/tests/sfx_timeline_ground_truth.rs`, one test
  `hd_s_race_cues_play_the_lists_the_bank_authors` loading the banks once and running named checks):
  `hd_s_speedup_pad_is_a_body_and_two_rear_whooshes_for_the_player_and_one_for_others` (player: 3 voices at ticks 0, 0,
  10, angles 0/220/140, one shared bend inside two semitones, left/right levels through the mixer; another craft: 2
  voices, the whoosh at tick 0 or 5) and `hd_s_explosion_and_launch_cues_play_their_layered_voices` (voices per play and
  last tick per cue, the rocket's hard left/right pair, `ABSORB` silent for another craft, and the census: only
  `.COLLISIONS` is flat among the one-shot cues) and `hd_s_plasma_hit_wall_detunes_from_play_to_play` (the 100 % bend).
  The first two were run with `walks_cue_variables` off and both fail (1 voice, not 3; 1 voice, not 10).
- **Census** of `oag-game <hd iso> --race --dry-run` with `RUST_LOG=debug` (51 cue lines): timelines 16 before, 38 after;
  flat picks 35 before, 13 after (`.COLLISIONS`, 11 held cues, speech `cont_elim`).
- **Mix**: layered voices were not dropped. With the mixer's limiter off, the share of audible output samples that hard
  clip, worst of 40 draws: `QUAKELAUNCH` 15.6 % (a timeline before this change too; a single voice 4.1 %), `REPULSOR`
  9.9 %, `CANNONEXPLSHIP` 9.2 %, `SHURIKENEXPL` (17 voices) 4.9 %, `ROCKEXPLSHIP` 4.9 %, `REPULSORHIT` 4.1 %; every other
  cue under 3 %. The game's limiter is on.
- **Not modelled by the timeline walk, so a list that has one keeps its flat pick** (the runner of
  [Held cues run as lists](#held-cues-run-as-lists) does run `0x1c`): `0x1c` (fixed bend), `0x26` (wait for voices), `0x04`
  (modulators), `0x29` (key off), a nonzero `0x1a` wait, and a variable outside the handler's four. None of the one-shot
  cues walked above has one.

**2026-11-16, lane `hd-impact`: the collision family is wired.** What computes the severity and
the surface is read ([collision-cues.md](collision-cues.md)), `.COLLISIONS` no longer keeps a flat
pick for a contact, and `.GRIND`, `.COLLSHIELD` and `.GRINDSHIELD` (row 6 of the audit) play. The
"Severity and surface stay 0" bullet above describes the engine before that.

## Modulators (`0x04`)

2026-11-30, lane `hd-held-cues`. Static reading of the HD executable; not run against RPCS3 and not heard.

### The record

A `0x04` command's operand is an offset into the bank's parameter block (the same base a key-on's
descriptor uses), to a 16-byte record, big-endian:

| Bytes | Field | Handler field (slot base `handler + 0xb4 + slot * 0x34`) |
| --- | --- | --- |
| `0` | slot, `0..3` | selects the slot |
| `1` | target (`0` unlinks the slot) | `+0x02` |
| `2` | the other slot, for targets `5` and `6` | `+0x03` |
| `3` | shape | `+0x00` |
| `4..6` | square-wave duty | `+0x18` (shape `2` only) |
| `6..8` | depth | `+0x06`, base `+0x08` |
| `8..10` | flags: bit `0` inverts the wave, bit `1` draws the start phase | `+0x04` |
| `10..12` | start phase, in the 2048 units of one period (ignored with bit `1`) | `+0x0c` = `phase << 16` |
| `12..16` | step per sound tick | `+0x10`, base `+0x14` |

`Scream_DoGrainModulator` (`0x006265d0`) writes those and calls `Scream_LfoStart` (`0x006285f0`), which
computes the range, links the slot into a global list (`Scream_LfoLink`, `0x00628040`, at most 10) and
applies it once. A second `0x04` on a slot overwrites it, and a linked slot keeps its place in the list.
**The offsets are the handler's**, not a voice's: one field per target, written by whichever
modulator ran last, so two modulators on one target do not add.

### The clock

`Scream_MasterTick` calls `Scream_LfoTick` (`0x00628420`) after the handlers' lists on every sound tick whose
count is a multiple of `g_ScreamLfoPeriod` (`0x0091e6d4`). The system init `0x00627ae0` writes that word from
its fourth argument (`stw r25` through TOC slot `0x008c0094`), and its one caller, `0x00631840`, passes `2`, so
the modulators run at **120 Hz**. The walk is the linked list's order.

Each application (`Scream_LfoSample`, `0x00627eb8`) reads the wave at the old phase, then adds
`step * 2` and subtracts `0x08000000` once past `0x07ffffff`. The wave takes `phase >> 16`, `0..2047`, so a
period is `0x08000000 / step` sound ticks.

### Targets

The jump table at `0x00628228` (`Scream_LfoApply`, `0x006281e0`), `w` the wave in about `-32767..32767`:

| Target | Handler field | Offset | Range (`Scream_LfoCalcRange`, `0x006280c0`) | Effect |
| ---: | --- | --- | --- | --- |
| `0` | none | | | |
| `1` | `+0x84` | `((w - 0x7fff) * range) >> 16`, so `-range..0` | `(s8)cue volume * depth >> 10` | added to the handler volume ahead of the squared level law (`Scream_ComputeHwLevel`): **volume only falls** |
| `2` | `+0x90` | `(w * range) >> 15` | `depth * 180 >> 10` degrees | added to every voice's pan angle |
| `3` | `+0x9c` | `(w * range) >> 15` | `depth * 0x17d0 >> 10` | added to the voices' pitch offset |
| `4` | `+0x98` | `(w * range) >> 15` | `depth * 0x7fff >> 10` | added to the bend `+0x9a` that `0x1b`/`0x1c` set, clamped to `s16` (`Scream_UpdateVoiceBend`) |
| `5` | slot `[2]`'s step | | | modulates another modulator's rate |
| `6` | slot `[2]`'s depth | | | modulates another modulator's depth |

A volume or pan write recomputes the handler's voices (`0x00624c98`); a pitch or bend write re-pitches them.
A key-on reads the same fields (`Scream_OpKeyOn`), so a voice keyed later starts modulated. Confidence 90.
**The range is from the cue record's volume byte**, not from the volume the handler was started at.

### Shapes

The wave table is the OPD list at `0x009276c8`, indexed by shape: `0` zero, `1` cosine, `2` square, `3`
triangle, `4` sawtooth, `5` sample and hold. Only `1` and `5` are used by the held cues.

- `1` (`Scream_LfoShapeCosine`, `0x00627d28`): a quarter-wave of 513 halfwords at
  `g_ScreamLfoCosineTable` (`0x0091e2d0`), mirrored over the four quarters of the 2048-unit period.
  All 513 entries equal `trunc(32767 * cos(i * pi / 1024))`, so the engine computes them.
- `5` (`Scream_LfoShapeRandom`, `0x00628500`): `Scream_LfoStart` draws `value = (r1 & 0x7fff) * -(r2 & 1)`
  and sets a flag. Each sample in the upper half (`> 1023`) with the flag set clears it and draws
  `((r << 1) & 0xfffe) - 0x7ffe`; each sample in the lower half with the flag clear sets it and draws as at the
  start. Otherwise the value holds. Confidence 85.

Bit `0` of the flags negates the wave after it is read.

### The records the held cues author

All four in `weapons.bnk` (`DATA00`; `DATA01`'s is the same file), cue volumes as stored:

| Cue | Slot | Target | Shape | Depth | Flags | Step | What it is |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| `~SHIELD`, var2 0 or 1 | 0 | pan | cos | 1024 | 0 | `0x44444` | 2.0 s sweep, replaced at once by the next line |
| `~SHIELD`, var2 0 or 1 | 0 | pan | cos | 1024 | inverted | `0x51eb8` | the sweep in force: +/-180 degrees, 1.67 s |
| `~LEACHATTACH`, var0 not 2 | 0 | pan | cos | 1024 | 0 | `0x88888` | 1.0 s |
| `~LEACHATTACH`, var0 not 2 | 1 | pan | cos | 1024 | inverted | `0x88888` | wins over slot 0, linked later |
| `~LEACHATTACH`, var0 2 | 0 | volume | cos | 512 | 0 | `0xd55555` | 25 Hz tremolo, range 55 of 110 |
| `~MISSILETVL` | 0 | bend | random | 102 | 0 | `0x222222` | +/-3263, a new step every quarter second |
| `~SHIP_DESTROYED` | 0 | volume | random | 512 | 0 | `0x88888` | range 60 of 120 |

`~SHIELD`'s list ends inside its start call and `~LEACHATTACH`'s within 15 ticks: **the modulators outlive the
list**, run by the global tick while the handler lives.

## Held cues run as lists

2026-11-27, lane `hd-held-race-cues`. `~BLOWUP` and `~ROCKLOCK` (`weapons.bnk` cues 50 and 55; HD has no `hud.bnk`) play
through `oag_formats::sblk::runner` on HD's layout and 240 Hz tick, in place of one flat waveform. The command lists:

```text
~BLOWUP   cue volume 110             ~ROCKLOCK   cue volume 60
01 .. 38   d0    0 deg, vol 110      15           d0
01 .. dc   d0    0 deg, vol 110      22 00 01 00  d0    unless var0 == 0, skip the next
01 .. 80   d0    0 deg, vol 80       1c 00        d50   bend 0
15         d0                        22 00 01 01  d0    unless var0 == 1, skip the next
01 .. 24   d0   90 deg, vol 50       1c 06        d15   bend 6
01 .. c8   d5  270 deg, vol 50       01 .. 84     d0    150 deg, bend range 12/12
01 .. 6c   d0    0 deg, vol 110      01 .. 28     d3    210 deg, bend range 12/12
1a 000000  d40                       16           d0
16         d0
```

| Cue | State | Cadence (240 Hz ticks) | Bend | Confidence |
| --- | --- | --- | --- | --- |
| `~ROCKLOCK` | variable 0 = 0 (seeking) | a pair every 53 (221 ms); the first beep at tick 50 | 0 | 90 |
| `~ROCKLOCK` | variable 0 = 1 (locked) | a pair every 18 (75 ms): the skipped `1c 00` takes its 50-tick wait with it | `6 * 0x7fff / 0x7f` = 1548, +0.567 semitone through 12/12 | 90 |
| `~BLOWUP` | none | three voices at the start, then the 90/270 pair (270 at +5) and a centred hit every 45 | none | 88 |

The tick and the stepper are the ones [sound.md](sound.md) reads (`Scream_TickCommandList` `0x006253d0`,
`Scream_StepCommandList` `0x00625218`), with the same countdown, the same extra tick from a second `0x16` in a tick and the
same end of list as Pulse's. Read this pass:

- `Scream_DoGrainSetBend` (`0x006242b0`): `a < 0` gives `a << 8`, else `(a * 0x8000 - a) / 0x7f`, to
  `Scream_SetVoiceBend` on the handler. The bend reaches the voices already keyed.
- `Scream_DoGrainAlternate` (`0x00625e88`): `rand16 % a`, advanced by one when it equals the last pick (kept in the
  bank's own command byte `c`); `stride` commands run, then the rest of the group is skipped. A group opened inside one
  stops the handler. The runner keeps `c` per play, seeded from the bank (**chosen**; no held cue wired here has a group).
- `Scream_DoGrainGoto` (`0x006255f8`): the first `0x23` with `a` equal to the id; a ninth goto in one tick stays put
  and waits one more tick; no match stops the handler. The depth counter is a global (`*0x008c0038 + 0x20`)
  whose reset is the stop path's (below) and otherwise unread; the runner counts per handler per tick (**chosen**; no
  wired cue has a goto).
- `Scream_SetCueParameter` (`0x00624418`, behind the thunk `0x006774c8` -> `0x0062b2d0`) writes `handler + 0xa4 + index`
  for index 0 to 3, the bytes the guard reads. Confidence 90.
- `HudSight_UpdateTone` (`0x00087fa8`) starts `~ROCKLOCK` with `Sound_PlayBankCue(..., 0x400, 0, 0, 0, 0)` (no variable
  block, so all four read 0), writes variable 0 each pass (state `1` writes 0, state `2` writes 1) and stops the handle at
  state 0. State `2` as "locked" is read off the list it selects, not off the state's writer. Confidence 80.

**`~BLOWUP` has no trigger on HD.** The executable holds no `BLOWUP` string, and HD's destroyed craft plays
`EXPLBIG`, `~SHIP_DESTROYED` and `~SHIP_ONFIRE` ([ship-destroy.md](ship-destroy.md), "Sound on HD"). The program is built
and tested, and nothing starts it.

**Not run against RPCS3.** The cadences are read from the bank and the handlers, not heard on the original.

Wired: `Bank::cue_runner_modelled` (`WalkModel::cue_variables`), `oag_sound::sfx::layers::program` on the PS3 tick
(rear angles pan as `sin(angle)`), `repeating::Playing` (the handler's bend to every live voice). It refuses a list with
`0x05`, `0x26`, `0x29` or a global variable (`0x1b` runs since 2026-11-27, below, and `0x04` since 2026-11-30, [Modulators](#modulators-0x04), where its record names a target and shape the engine runs). Tests: `crates/formats/src/sblk/runner/tests.rs`,
`hd_sound_ground_truth::hd_s_blowup_and_rocklock_run_their_lists`,
`sfx_repeating_ground_truth::hd_s_*`.

## Held cues the game starts and stops

2026-11-27, lane `hd-held-cues-2`. `~AUTOPILOT`, `~PLASMATVL`, `~ROCKETTVL`, `~SHURIKENTRAVEL` and `~QUAKETRAVEL`
now run their lists on HD, opened and released where the original does it. Static reading of the HD executable; not run
against RPCS3 and not heard.

### The lists

```text
~AUTOPILOT   01 01 01 (0 deg, d0)  01 90 deg loop (d0)  01 270 deg loop (d10)  15 (d22)  19 08 01
             eight one-shots at +-10/20/30/40 deg  16  2b  01 (d0)  01 (d15)
~PLASMATVL   1b 64    01 loop, bend 1/3    15    01  01 (d2)    16 (d31)
~SHURIKENTRAVEL        01 loop             15    01  01 (d2)    16 (d31)
~ROCKETTVL   1b 64    01 loop, bend 0/0
~QUAKETRAVEL 1b 64    01 270 deg loop, bend 2/2    01 90 deg loop, bend 3/3 (d15)
```

`~MISSILETVL` also starts a modulator and runs since 2026-11-30 (below). `~ROCKETTVL`'s loop has no bend range, so its list sounds like
the single waveform did.

### `0x1b` and the stop

- `Scream_DoGrainRandomBend` (`0x00625d50`): `bend = ((rand16 % 0x7fff) * 0xffff / 0x7fff - 0x8000) * (s8)a / 100`,
  truncating, to `Scream_SetVoiceBend` on the handler, so it reaches voices already keyed. The same arithmetic as
  Pulse's (`oag_formats::sblk::pitch::random_bend_word`).
- A game stop is `Scream_StopSound` (`0x0062c2d0`), then `0x0062de08`, then for a bank cue
  `Scream_StopHandlerSound` (`0x00626350`): `0x0062de08` branches on bits 24 to 28 of the handle word, 5 goes there,
  and the SBlk start routine (`0x00626e78`) allocates its handler through `0x00623be8`, which asks `0x0062d248` for
  type 5. `Scream_FindStopMarker` (`0x00623428`) returns the index of the first
  `0x2b` (`'+'`) that is not the last command. If there is one, the program counter is set past it, the handler's voices
  are keyed off (`0x0062fd98`), the goto depth word (`*0x008c0038 + 0x20`) is zeroed and `Scream_StepCommandList` is
  called until it returns non-zero or runs off the end. That loop never reads the countdown, so **the delays of the tail
  are ignored**. If there is none, the voices are only keyed off. Confidence 90.
- So `~AUTOPILOT`'s two commands after the `0x2b`, which its loop can never reach, play together when the Autopilot
  stops. None of the four travel lists has a `0x2b`.

### Who starts and stops them

A cue whose name starts with `~`, played on an emitter, is held: `SoundEmitterCue_Init` (`0x002fee20`) writes the cue
record's pointer into the slot the caller passed and marks the record. `SoundEmitterCue_Stop` (`0x002fea88`) is
`Scream_StopSound` on it; `SoundEmitter_Release` (`0x002fd528`) with `1` stops every record of the emitter.

| Cue | Started | Stopped | Conf |
| --- | --- | --- | --- |
| `~AUTOPILOT` | `0x000ea79c`, the weapon-fire jump table's case 6 (function `0x000ea0c8`): `Sound_PlayBankCue`, volume `0x400`, no variable block, handle `ship+0x5ee8`; the player's craft only (role word `+0x628c == 0`), behind a race-state test (`+0x1970`) | `Autopilot_Update` (`0x00129988`) when the timer reaches 0: `Scream_StopSound` | 88 |
| `~PLASMATVL` | `0x0011fa20` in `Plasma_Launch`, at charge expiry, handle `projectile+0x68` | `0x0011ebf0`, before `PLASMAHITWALL` | 85 |
| `~ROCKETTVL` | `0x001251f8`, handle `+0x58` | `0x0014c690`, before `ROCKEXPLWALL`/`ROCKEXPLSHIP` | 85 |
| `~SHURIKENTRAVEL` | `0x00159dd0`, handle `+0x58` | `0x0014f728`, before `SHURIKENEXPL` | 82 |
| `~QUAKETRAVEL` | `Quake_Update` (`0x002d36cc`), with the first-frame `WO_QUAKE` spawn | `Quake_Update` (`0x002d3368`): `SoundEmitter_Release(emitter, 1)` | 82 |

The four whose lists need the modulators, wired 2026-11-30:

| Cue | Started | Stopped | Conf |
| --- | --- | --- | --- |
| `~SHIELD` | `Craft_ActivateShield` (`0x000d5610`): `SoundEmitter_PlayCue` on the craft's emitter `ship+0x5ee0`, handle `ship+0x5ee4`, **for the player and every other craft** | not read on HD; released when the shield drops, as Pulse | 80 |
| `~LEACHATTACH` | `0x00154558` (from `LeachBeamManager_Fire` and `0x0013d280`): `SoundEmitter_PlayCue` on the **owner's** craft emitter `ship+0x5ee0` | not read on HD; released when the beam retires | 75 |
| `~MISSILETVL` | not read; opened while the Missile flies, as the Rocket's | not read; released when it ends | inherited |
| `~SHIP_DESTROYED` | [ship-destroy.md](ship-destroy.md) row 3 | row 15 | 82 |

None of the four lists but `~SHIELD` has a `0x2b`, and `~SHIELD`'s tail is a goto to its end, so a stop only keys
the voices off.

**Cue variables.** `~SHIELD`'s command 0 branches on variable 2: the player's is `1` (live, above), which takes
the block with the two `0x04`s. `~LEACHATTACH` branches on variable 0 of the owner's craft emitter. A collision
writes that word for every craft but the player (`0x000d9014`, [collision-cues.md](collision-cues.md)) and it is
never reset, so the engine hands another craft's beam the severity of that craft's last collision cue, and the
player's beam `0`. Other writers of the emitter's word were not searched for (confidence 70).

HD never hands out a Shuriken ([pickup-draw.md](pickup-draw.md)), so `~SHURIKENTRAVEL` is not heard in a HD race.
The engine opens and releases each on what it already had (Autopilot timer above 0; the bolt flying, after the Plasma's
charge; the wave existing), so no condition moved. The `~AUTOPILOT` start's two gates, `+0x1970 == 2` on `0x00054628`'s
object and the two-global test at `0x000ea738`, are not mapped to anything here: **open**.

### Wired

`Bank::cue_runner_modelled` runs `0x1b`; `Runner::release` runs the tail. `CueTables::runs_hd_list` names the five
cues, and `Banks` builds their programs on the PS3 tick only, so Pulse, Pure, PS2 and 2048 are unchanged.
`repeating::Held::drive_autopilot` holds `~AUTOPILOT` (dry); `TravelVoices` holds an open `Playing` per slot and
re-places its voices each tick, each keeping its own angle from the emitter (`Playing::place`). Leaving a race stops
them without a tail. A pool that reclaims a travel loop does not restart it (**chosen**; HD's pool is grown).

`~SHIELD`, `~LEACHATTACH`, `~MISSILETVL` and `~SHIP_DESTROYED` joined them on 2026-11-30:
`oag_formats::sblk::runner::lfo` holds the modulators, the runner stays live after its list ends while one runs, and
`repeating::Playing` writes the pan offset and the level onto its voices. `repeating::Held::drive_shield`,
`LeachVoices`, `TravelVoices` and `slot_held` open them. Differences from the original:

- The modulators step at 120 Hz inside the runner, but the mixer takes the result once per simulation tick
  (60 Hz). Only `~LEACHATTACH`'s 25 Hz tremolo is coarse enough for that to show.
- The period clock is the handle's own tick count, not `Scream_MasterTick`'s global one (**chosen**).
- The global cap of ten linked modulators is not modelled.
- A volume modulator is applied to the cue's volume, not to the attenuated handler volume (**chosen**).
- The player's `~SHIELD` stays dry; the original plays it, as every craft's, on the craft's emitter.

### Every craft's shield and the owner's beam emitter

2026-11-30, lane `hd-cue-placement`.

- **`~SHIELD` on the other crafts.** Each shielded craft but the player's holds its own list on its emitter
  (`200.0` radius, voices riding the craft), opened and released by that craft's shield timer. The list starts
  with variable 2 = 2, whose block keys two loops and no modulator, against the player's three and a pan sweep
  (`hd_sound_ground_truth`). Out of the craft emitter's range the port does not hold it and opens it over on the way back in ([emitter-range.md](emitter-range.md)). Pool cost on an
  eight-craft field: 3 for the player and 2 per opponent, 17 of HD's 128, with no refused voice
  (`sfx_hd_held_ground_truth::hd_s_held_cues_ride_the_emitter_of_the_craft_they_belong_to`).
- **`~LEACHATTACH` from the firing craft**, at the craft emitter's `200.0`, not the beam's `600.0` (the radius
  is `SoundEmitter_Init`'s; no write to the craft emitter's `+0x38` was searched for, so it is confidence 70).
  The emitter is title data, `SoundBanks::leach_attach` (`OwnerCraft` on HD, `BeamMidpoint` elsewhere).
  `~LEACHATTACH`'s list reads variable 0 alone: its key-ons, level and pan are the same at variable 2 = 0 to 3.
  Superseded for the range (2026-12-22): the craft emitter is given slot 27's pair, 30/450
  ([emitter-range.md](emitter-range.md)), and the port levels `~SHIELD` and `~LEACHATTACH` in it.
- **Who raises a shield.** Opponents raise a held Shield on the original's setup since 2026-11-30
  ([weapon-ai-fire.md](weapon-ai-fire.md#the-per-weapon-setups-and-the-shield-read-2026-11-30)): a headless HD
  single race, seed 1, opened `~SHIELD` on opponent slots 2, 4, 6 (twice) and 7 (twice) in 7,800 ticks, against
  none before (`oag-game <hd> --race --mode single_race --autopilot --seed 1 --screenshot F --ticks 7800
  --dump-audio W`, `RUST_LOG=oag_sound=trace`). In an Eliminator an absorb raises a
  one-second Shield (`Race::eliminator_absorb`), and a headless HD Eliminator logged opens on slots 1 and 3 to 7
  (`oag-game <hd> --race --mode eliminator --autopilot --ticks 10800`, `RUST_LOG=oag_sound=trace`).
- **2048: ported (2026-12-16), with one difference.** `~SHIELD` rides each craft's emitter as here;
  `~NGP_LEACHATTACH` plays on the **beam's** emitter with its variables zero, so its variable 0 branch never
  changes ([handler-modulators.md](../vita-2048-eu-v104/handler-modulators.md)).
- **Omega: checked, applies, not wired**, for both: it authors `_SHIELD` beside the player's `_SHIELD_PC` and
  `_NGP_LEACHATTACH` ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)), but whether its executable plays
  `_SHIELD` for other crafts and which emitter the beam uses are unread, so its player-only shield and midpoint stay.

The loader report of `--race --dry-run` (68 `sfx:` lines) kept its 46 timeline lines; the four cues moved from a
flat set to "plays its list as a repeating program" (7 to 11). Tests: `sblk::runner::tests` and
`sblk::runner::lfo::tests`, `hd_sound_ground_truth::hd_s_blowup_and_rocklock_run_their_lists` (four named checks),
`sfx_repeating_ground_truth::hd_s_held_lists_render_and_release`,
`sfx_hd_held_ground_truth` and `hd_destroyed_sound_ground_truth::the_held_loops_open_and_close_in_the_mixer`.

Tests: `crates/formats/src/sblk/runner/tests.rs`, `hd_sound_ground_truth::hd_s_blowup_and_rocklock_run_their_lists`,
`sfx_repeating_ground_truth::hd_s_travel_list_*` and `hd_s_held_lists_*`, `crates/game/tests/sfx_hd_held_ground_truth.rs`.

### Lineage

- **2048: checked, applies in shape, not wired.** The Vita `weapons.bnk` authors `~PLASMATVL`, `~ROCKETTVL`,
  `~SHURIKENTRAVEL`, `~QUAKETRAVEL`, `~BLOWUP` and `~ROCKLOCK` with the same command shapes, waits and operands
  (little-endian layout), and `~AUTOPILOT` with `0x30` where HD has `0x19`. 2048's own events play
  `Weapons_NGP.bnk` instead. The Vita `0x1b` is this one's law with the percent in the **low** byte
  ([handler-modulators.md](../vita-2048-eu-v104/handler-modulators.md)).
- **Omega: checked, differs.** Wwise events; the loader's lines are unchanged and its held cues keep
  [wwise-cues.md](../ps4-omega-eu/wwise-cues.md)'s path.
- **2048, modulators: checked, differs (2026-12-16).** `Weapons_NGP.bnk` authors `~SHIELD`, `~LEACHATTACH` and
  `~SHIP_DESTROYED` with the same records byte for byte after the swap (targets, shapes, depths, flags, steps);
  `~LEACHATTACH`'s guard reads variable 0 in the Vita byte order, and `~SHIP_DESTROYED` has `0x30` where HD has
  `0x19`. No cue hashes to `~MISSILETVL` there. The Vita `0x04` handler does something else
  with each target (linear and inverted level, a pan that turns a whole circle on one half of the wave), so 2048
  runs its own law ([handler-modulators.md](../vita-2048-eu-v104/handler-modulators.md), "Against HD").

## Lineage

- **2048, contact cues: ported (2026-12-15).** `.COLLISIONS_1`, `.COLLSHIELD`, `.GRIND` and `.GRINDSHIELD` of `shipHD.bnk` walk per block of variables on the Vita handlers, the guards reading them as the handler's parameters; the rest of 2048's race cues keep the flat pick ([collision-cues.md](collision-cues.md), "Lineage").
- **Held cues, 2048: checked, applies, not wired.** The Vita `weapons.bnk` ships `~BLOWUP` and `~ROCKLOCK` with the same
  command shapes, waits (50, 15, 40) and bend 6, with Pulse's operand byte order (`22 00 01 01`'s threshold in the
  high byte). Its `0x1c` and guard handlers are unread, so the PS3 layout is not borrowed for it.
- **Held cues, Omega: checked, differs.** `_NGP_ShipDeath` and `_NGP_MissileLock` are Wwise events.
- **2048: checked, applies in shape, not wired.** `weapons.bnk` (79 cues) and `shipHD.bnk` (100 cues) carry `0x22` guards
  too (28 and 58 commands, run through the Vita walk), among `0x04`, `0x1a`, `0x1b`, `0x1c` and `0x29`. Their handlers are
  the Vita ones (`WalkModel::vita`: marker ids in the low byte, `0x2e` for the random goto): the guard's byte positions and
  which variable is the perspective are unread, and 2048's tick is the Vita race build's (`SequenceTick::Vita` is wired for
  the countdown only). The race loader asks the hashed bank by spelled name and loads none of these cues, so they are
  silent there ([2048-audio.md](../../../formats/2048-audio.md)); the walk here is HD's, not borrowed for it.
- **Omega: checked, differs.** Its banks are Wwise: a cue's perspective is a separate authored event (`<cue>_PC__<bank>`,
  the player's version, already played through `Banks::player_timelines`) and switch containers, not variables in a list.
  The `variables` table does not apply.
