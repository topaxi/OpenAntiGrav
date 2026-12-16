# 2048's handler modulators and random bend: list opcodes `0x04` and `0x1b`

`/2048/eboot-vita-2048-eu-v104.elf` (ARM Thumb, SCREAM 7.0.29), read 2026-12-16. Both handlers were read
statically and then **run**: the executable's own code, in Unicorn, on the disc's own records ("Run" below).
No console or emulator capture exists, so what reaches the glass end of the audio chain (NGS) is static.

| Address | Name | Confidence | Reading |
| --- | --- | --- | --- |
| `0x8134f678` | `Scream_OpRandomPitchbend` | 90 | `0x1b`: draws the handler's random bend and marks its voices for a re-pitch |
| `0x81356642` | `Scream_MarkVoicesForPitch` | 80 | Sets the pitch-dirty flag on every voice in the handler's mask (`+0x14`..) |
| `0x8134ee78` | `Scream_OpLfo` | 90 | `0x04`: hands the 16-byte record to `Scream_LfoStart` |
| `0x81351f6a` | `Scream_LfoStart` | 90 | Configures one of the handler's four slots, links it, applies it once and drops the result |
| `0x81351cd4` | `Scream_LfoApply` | 90 | The wave at the phase, scaled for the target; moves the phase on |
| `0x813521a2` | `Scream_LfoTick` | 90 | Walks the linked slots every second master tick and writes each result to its handler |
| `0x81352138` | `Scream_LfoUnlinkAll` | 88 | Takes a handler's slots off the list when the handler stops or its last voice ends |

`Scream_OpLfo` was named on [countdown-voice.md](countdown-voice.md), `Scream_ComputePitchRatio` (`0x8135718a`) on
[crossfader.md](crossfader.md). The dispatch table is `0x8153b4e0`.

The 90s are for an unambiguous listing whose own code, run alone on shipped records, returns what the reading
says. Short of the top band: nobody has watched the game itself run it.

## `0x1b`: the random bend

```text
r    = 16-bit draw (0x81352bde)
bend = clamp(2r / 65535 - 1, -1, 1) * (s8)(operand & 0xff) * 0.01      -> handler+0x158
every voice in the handler's mask is marked pitch-dirty
```

- It **sets the handler's field**: a voice already keyed is re-pitched at the next update, and one keyed later
  starts from the same field. There is no ramp.
- The percent is the operand's **low** byte. HD's is the high byte of the same law
  ([cue-variables.md](../ps3-hdfury-eu/cue-variables.md)).
- `Scream_ComputePitchRatio` turns the bend into semitones linearly through each voice's own descriptor range
  (down and up, whole semitones), 128 units to the semitone.
- **A child is not reached.** A `0x05` child (`0x813511d4`) opens its own handler from the parent's `+0x120`,
  `+0x12c`, `+0x13c`, `+0x144` and `+0x154`; `+0x158` and the modulator fields are not among them.
- A child record with no index, hash zero and an empty name (`QUAKEHIT`'s first command) finds nothing in any
  bank; the command returns zero and does nothing.

## `0x04`: the modulator

The record, little-endian, at the operand's offset into the bank's parameter block:

| Bytes | Meaning |
| --- | --- |
| `0` | slot, `% 4` (0x30 bytes each at `handler+0x5c`) |
| `1` | target: `0` unlink, `1` volume, `2` pan, `3` pitch, `4` bend, `5` and `6` the other slot's step and depth |
| `2` | the other slot |
| `3` | shape: `1` cosine, `5` sample and hold; the others are not authored by any cue below |
| `4..6` | duty |
| `6..8` | depth, `1024` the whole |
| `8..10` | flags: bit `0` inverts the wave, bit `1` draws the start phase |
| `10..12` | start phase, `0..2047` |
| `12..16` | phase step per master tick; a period is `0x8000000` |

- **Rate.** `Scream_RunMasterTicks` (`0x81354b74`, 240 Hz) calls `Scream_LfoTick` on even ticks, with the step
  doubled: 120 Hz. The output is committed once per 512 frames at 48 kHz (93.75 Hz) by the NGS callback
  `0x813581e4`; whether NGS ramps between two commits is unread. This port steps at 120 Hz without a ramp.
- **Phase.** A cosine starts a quarter period (`0x2000000`) past the authored phase, so at a zero crossing.
  `Scream_LfoStart` applies the wave once into a struct nobody reads: only the phase moves, and the first
  offset is heard at the next `Scream_LfoTick`.
- **Order.** Slots are appended to one global list (head `0x8153b9bc`, at most ten). A slot started again keeps
  its place. Two slots on one target do not add: the one linked later writes last.
- **End.** A modulator outlives its list. It stops when the handler does, or when its last voice ends, or when a
  record with target `0` unlinks its slot, which leaves the last offset standing.

With `w` the wave, `-32767..32767`, and `d = depth / 1024`:

| Target | Written to | Law |
| --- | --- | --- |
| volume | `+0x124` | `1 - (w + 0x7fff) / 65534 * d`, clamped `0..1`: a **linear** factor on the level |
| pan | degrees added to every voice's angle | `trunc(d * 360 * w / 32767)`, **a negative result becomes 0**, `% 360` |
| pitch | added to the note | `w / 32767 * d * 7680`, clamped to `+-0x1e00`; 128 to the semitone |

**The pan half that rests** is the conversion: `vcvt.u32.f32` saturates a negative at zero. A full-depth pan
therefore carries the voices once round the listener in half a period and leaves them at their authored angles
for the other half.

**The volume factor is linear** because the level is ("The level chain" below).

## The level chain

A voice's level is plain multiplication from the bank's bytes to the NGS volume matrix (confidence 88). Read
2026-12-16 on the v1.04 executable:

| Where | What |
| --- | --- |
| key-on, `0x8134e77e` | the waveform's volume byte (its descriptor `+1`) `/ 127`, stored in the voice at `+0x30` |
| `0x8135056a` | a cue record's volume byte `/ 127`, stored in the handler at `+0x11c` |
| `0x81356c4c` | the voice's level: `+0x30` x group x master x the handler's `+0x11c`, `+0x120`, `+0x124`, `+0x128` |
| `0x8135ad0e` | level x the voice's three scales (`1.0` at key-on) is the dry level the matrix gets |
| pan pair `0x8135c8b0` | each ear is level x `cos(d / 2)` of its distance `d` from the speaker (table `0x81502f98`), the two renormalised to a sum of squares of at most 1 |

The group table (`0x8153bca8`) and the master (`0x8153bca4`) are all `1.0` in the image. So a centred voice of `cue` and `waveform` volume has level `cue / 127 * waveform / 127`,
with unit power across the ears: the port's equal-power pan times that product. There is no factor of 2.

It covers every voice a cue keys on: weapon, menu, contact and circuit-emitter cues, and the engine,
gearbox and air-brake voices too, because the crossfader starts its layers as ordinary cues
(`XFadeSystem_StartLayer` calls `Scream_StartCueByIndex` or `ByName`, [`crossfader.md`](crossfader.md)). The
other caller of the voice allocator, `0x81360884`, is the streamed-audio path (`snd_stream_scream.cpp`, level
`1.0`) and reads no bank byte. Unread on the Vita, and unchanged: the distance attenuation (`volume_curve`,
Pulse's), how a crossfade layer's gain curve reaches the handler, and the rear half of the pan law. The `0x04`
volume modulator 2048 runs (`oag_formats::sblk::modulator`) was already linear.

### Against HD

The record and the slots are HD's byte for byte; the laws are not, so neither title's reader serves the other:

| | HD | 2048 |
| --- | --- | --- |
| volume | lowest where the wave is lowest, through HD's curve | lowest where the wave is **highest**, linear |
| pan | swings both ways | positive half only, a whole circle |
| cosine's start | at its peak | a quarter period on |
| the start | writes its offset | writes nothing |

## Run

The executable's `0x8134f678`, `0x81351f6a` and `0x813521a2` run in Unicorn over records copied from
`Weapons_NGP.bnk` and `Ship_NGP.bnk`. 400 draws of `0x1b` at 100 percent spanned `-0.992..0.998`, at 20
`+-0.1998`, at 5 `+-0.05`. Offsets by application (120 a second, the first at 0):

| Record | Offsets |
| --- | --- |
| `~SHIELD`, both records in one tick (the second takes the slot) | degrees 11, 22, 33, 44, 56 .. 359 at 49, then 1 at 99, 0 from 100 to 199 |
| `~SHIELD`'s first record alone | 0 to 119, then 8 at 120 and up to 359: the two halves the other way round |
| `NGP_LEACH` | pitch units -179, -359, -537 .. -3279 at 23, 179 at 60, 3445 at 90 |
| `~NGP_LEACHATTACH`, pan pair | degrees 18, 37, 56 .. 359 at 30, 0 from 60 to 119 |
| `~NGP_LEACHATTACH`, volume | 0.991, 0.875, 0.574, 0.533, 0.814, 1.000 |
| `flaps_l`, `flaps_r` | degrees 0, 0, 0, 0, 0, 10, 17, 17, 10, 0 |

`crates/formats/src/sblk/modulator/tests.rs` holds the port to these.

## The eight cues

Delays in master ticks; `30/330` is a pair of voices at those angles. `bend d/u` is the voice's range.

| Cue | What the opcode does |
| --- | --- |
| `NGP_Absorb` | `0x1b 100` after a 30/330 pair, then a pair by perspective. Every range is 0/0, so the bend is **inert**: the list just runs on |
| `NGP_PlasmaHitShip` | child `p_EXPLSMALL`, `0x1b 100`, a 90/270 pair (0/0), a centred voice (3/3) which it bends |
| `ROCKEXPLWALL` | child `p_EXPLSMALL`, `0x1b 100`, a centred voice (3/1), child `CANNONEXPLWALL`. Neither child is bent by it |
| `CANNONEXPLSHIP` | `0x1b`, one of four, `0x1b`, one of four; ranges 0/0, inert |
| `QUAKEHIT` | the blank child, `0x1b 100`, one voice (1/1) |
| `~SHIELD` | perspective 0: loops at 90, 270, 330; 1: at 0, 300, 60; both under two pan records on slot 0, the second (inverted, 1.67 s) superseding the first. 2: two centred loops, no modulator |
| `NGP_LEACH` | five one-shots, then at tick 75 a pitch modulator (depth 460, 1 s, 27 semitones either way) and a 90/270 pair |
| `~NGP_LEACHATTACH` | variable 0 not 2: a 30/330 strike, pan records on slots 0 and 1, loops at 30 and 330. Variable 0 = 2: a volume record (25 Hz, to half), loops at 30, 0, 330. Both then loop 90/270 |

**The variables they are handed.**

- `ABSORB` goes straight to the manager `0x81263db8` from `0x811b59cc` (the calls at `0x811b5bd0` and
  `0x811b5c6e`) with every stack argument zero: no emitter and **no variables**, so perspective 0 and the 90/270
  pair (88). HD plays it on the craft's emitter at 1.
- `~NGP_LEACHATTACH` plays on an emitter the beam takes from the pool (`0x811e9644`, `0x812641fa`), whose
  `SoundEmitter_Init` (`0x81260924`) zeroes all four variables (`+0x8c`..`+0x98`). `0x811e955a` writes only its
  position and range before the post (`0x811e96c6`). Variable 0 is therefore always 0: **the sweep plays and the
  tremolo is never reached** (85). HD posts it on the owner's craft emitter, whose variable 0 is the last
  contact's severity.
- `~SHIELD` plays on the craft's emitter (`0x811c6ca8`, [emitter-range.md](emitter-range.md)), so the player's
  block is 1 and every other craft's 2.

The stop: a handler stopped from outside runs on from its first `0x2b` (`0x8134d2ce`). In `~SHIELD` that is a
goto to the end, so nothing is keyed and the voices release.

## In the port

`oag_formats::sblk::modulator` is the law, `oag_audio`'s mixer steps it (`Mixer::start_modulator`, any law, one
per handler), `oag_sound::sfx::modulated` joins them. `~SHIELD` (the player's, and each other craft's own
block) and `~NGP_LEACHATTACH` run as held lists; the others as timelines. `flaps_l` and `flaps_r` play their
modulator too ([gearbox.md](gearbox.md)).

A play whose first voice is a child's used to escape its own cue's instance limit: the register dropped the
cue's copy before a voice had joined it. `ROCKEXPLSHIP` sounded without its limit of one because of that.

**Not run**: shapes `0`, `2`, `3`, `4` and targets `4`, `5`, `6` (no cue of `Weapons_NGP`, `Ship_NGP` or
`shipHD` authors them; such a list is still reported unread), the ten-slot cap, and `c_Burst`, `c_ElecArcA` and
`c_ElecArcB`, which loop with `0x15`/`0x16` as children.

## Lineage

- **Omega: checked, differs.** It plays Wwise events: `_SHIELD`, `_SHIELD_PC`, `_NGP_LEACHATTACH` and
  `NGP_LEACH` are `.bnk` events with their own layers and loops
  ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)). There is no SCREAM list and no opcode to run.
- **HD: own law**, read on its own executable ([cue-variables.md](../ps3-hdfury-eu/cue-variables.md), "Modulators").
- **Pulse: not ported.** 30 of its cues stop at `0x04`. Its law is unread; the mixer's modulator takes any.
