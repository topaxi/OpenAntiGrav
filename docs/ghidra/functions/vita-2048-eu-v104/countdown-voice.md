# 2048's race start: two cue families, chosen by the mode id

`/2048/eboot-vita-2048-eu-v104.elf`, read statically (decompile and disassembly), 2026-10-19, lanes
`race-countdown-audio` and `countdown-audio-2`. The two start functions are read at branch level and stay
`FUN_`; the command handlers below are named. Nothing here was captured live.

| Address | Reading | Confidence |
| --- | --- | --- |
| `0x811743e4` | The race-state setter (the sibling of Pulse's `RaceMode_SetState`). State 1 starts the countdown | 80 |
| `0x81175d12` | The countdown's end: runs when the whole seconds left reach zero (`(int)max(0, +0x11b44 - +0x11d48) == 0`), the same test as Pulse's `RaceMode_UpdateCountdown` | 80 |
| `0x81000930` | `GameMode_IsHdLineage`, already on [ships-effects.md](ships-effects.md): mode id `< 0x17` | 85 |

## What plays

State 1 (`0x811743e4`), when not in the `FUN_810016e8` case (the id is `2`, or the mode object's vtable `+0x60` says so):

| Mode id | Cue | Bank handle | Also |
| --- | --- | --- | --- |
| `< 0x17` (a named mode: Arcade, Zone, Elimination, ...) | `"ready"` | `DAT_818c4df4`, the race's speech bank | `"HBEAT"` from the same bank |
| `>= 0x17` (a CRC id: **2048's own campaign and multiplayer events**) | `"321_NGP"` | `DAT_818c4df0` | `"RACE_Combat_Start"` from the speech bank when `FUN_8100193c` (ids 7, 8, 0x14, or the combat flags) holds |

The end (`0x81175d12`), same split: `< 0x17` plays the name at `0x814820b0`, which reads **`"go"`**, from the
speech bank; `>= 0x17` plays `"Go_NGP"` from `DAT_818c4df0`, then `"Ship_Gear_up_PirProto"` when `FUN_8100188e`
holds. Priority argument `2` on all four.

[ships-effects.md](ships-effects.md) shows every named mode is below `0x17` and that none of the 577
instance names in `SP.xml` and `MP.xml` is in the table, so **2048's own events take the `321_NGP` / `Go_NGP`
side**, and only a free-play named mode takes `ready` / `go`.

## The gear-up beside Go_NGP (2026-12-21)

The end's event branch (`0x81175f6a` to `0x81175fbe`, inside `FUN_81175d12`) posts `Go_NGP` to the
speech manager, then, when `FUN_8100188e` (the Zone family) holds, `Ship_Gear_up_PirProto` through
`FUN_81263db8`: out of the ship bank (`DAT_818c4de0`), volume `1.0`, no emitter and no variables.
So a free-play named mode never posts it, and neither does the attract mode (`FUN_810016e8`).
Confidence 85, static. The cue is a pair at 90 and 270 degrees keyed at once.

The port raises `Cue::ZoneGearUp` on every `Mode::Zone` race's GO tick, on the effects bus, and
loads its sound into the held-back event start (`Crossfade::zone_event_go`,
`Banks::load_zone_event_go`), so an event alone hears it. An event of another kind on a Zone-list
circuit, and any other Zone-family mode, would have to join that gate. Pinned by
`vita_2048_countdown_ground_truth::a_zone_event_posts_the_gear_up_beside_go`,
`an_event_that_is_not_zone_posts_no_gear_up` and
`countdown::only_a_zone_race_raises_the_gear_up_and_on_the_go_tick`.
A free-play Zone race plays the named pair out of `speech_zone_NGP.bnk` (below).

**Omega: checked, applies, not wired** (see "Omega" below: the same condition posts it there).

## Which cue a name is: the `+0xc` field, not the bucket (2026-11-02, lane `countdown-voice`)

**Every table below used to name the wrong cues.** A v5 bank's name record is 16 bytes,
`{u32 name offset, u32 hash, u16 bucket, u16 next, u16 cue, u16}`. The lookup `FUN_813529f2` (called by
`Scream_FindCueByName`, which hashes with `FUN_81352b9c`) takes `bucket = hash % cue_count`
(`FUN_813b1400(hash, short at bank+0x16)`), checks the slot's u16 at `+8` equals the slot, walks the chain by
the u16 at `+10`, compares hash and string, and **returns the u16 at `+0xc`**. The reader returned the u16 at
`+8`, which is the bucket. Confidence 90: the decompile, plus two checks off the data.

- In `speech.bnk` the thirty names take thirty distinct `+0xc` values (a permutation of the thirty cues) and
  `+8` repeats (`ready`, `rockets` and `energycritical` all 21) and leaves eleven cues unnamed.
- `HBEAT`'s `+0xc` is cue 27, ten voices in three groups (3, 3, 4) on 125 / 205 / 205 ticks: **exactly HD's
  `HBEAT`** (`crates/raceplay/tests/countdown_voice_hd_ground_truth.rs`). The bucket gave cue 26, the
  Eliminator call.
- 33 hashed banks of the base archive, all names: `+8` and `+0xc` agree on a handful of names per bank, so
  the old reader was wrong for nearly every name it resolved, in every bank (the crossfade engine and the
  circuits' emitters included; see [2048-audio.md](../../../formats/2048-audio.md)).

## What the banks author (corrected)

| Cue | Bank | Cue index | Cue / commands | Body |
| --- | --- | --- | --- | --- |
| `ready` | `speech.bnk` | 0 | 1 command, a lone `0x08` | hands its voice to child cue 2, `321_GO`, as on HD |
| `321_GO` | `speech.bnk` | 2 | 16 commands | a goto over three stages (pairs of 1.62 s and 0.83 s on 125, 205, 205 ticks) to its marker, which keys a 3.00 s pair at 30 and 330 degrees |
| `go` | `speech.bnk` | 3 | 9 commands | a goto to its marker: a 5.14 s pair at 30 and 330 degrees (the cue holds three pairs of 2.72, 4.67 and 5.14 s) |
| `HBEAT` | `speech.bnk` | 27 | 15 commands | three groups of 3, 3 and 4 voices at ticks 125, 330 and 535 (1.75 s and 0.83 s clips), the last pair at 30 and 330 degrees |
| `321_NGP` | `Weapons_NGP.bnk` | 70 | 9 commands | three groups at ticks 125, 330 and 535: a 0.50 s voice at 0 and a 0.67 s pair at 90 and 270 degrees |
| `Go_NGP` | `Weapons_NGP.bnk` | 68 | 20 commands | one 0.66 s pair at 90 and 270 degrees keyed at tick 100, behind three `0x22` and gotos |
| `ready` / `go` / `321_GO` | `speech_det.bnk` | 0 / 2 / 1 | | the Detonator build; not re-read under the corrected field |

The walks are complete (no unread opcode, no unresolved child). Everything the earlier version of this
page said about `321_NGP` and `Go_NGP` (an `0x04` LFO, looping key-ons keyed off by `0x29`, four uniform
arms of one waveform) was read off cues 2 and 44 of `Weapons_NGP.bnk`, which are `PLASMA` and another
cue: **retracted**. The opcode handlers named below (`Scream_OpLfo` `0x8134ee78`, `Scream_OpKeyOffVoices`
`0x813502fa`, `Scream_OpGotoRandomMarker` `0x8134fe5c`, the 240 Hz master tick) are real and read
correctly; they just are not what these two cues use.

## The Vita opcode handlers, read 2026-10-19 (not what `321_NGP` and `Go_NGP` use)

The dispatch table is at `0x8153b4e0` (one 32-bit pointer per opcode, entry `n` at `+4n`; `0x01` and
`0x09` share `FUN_8134e77e`, the tone-grain start, found by searching the executable for its
address). It has Pulse's and HD's layout, and every handler logs its own name when tracing is on,
which names them.

| Opcode | Address | Name | Confidence | Reading |
| --- | --- | --- | --- | --- |
| `0x04` | `0x8134ee78` | `Scream_OpLfo` | 85 | Logs `"LFO"`, then `FUN_81351f6a` configures one of four 0x30-byte modulator slots (`byte0 % 4`) from a 16-byte record: `byte1` is what it drives (`FUN_81351cd4`'s switch: `1` volume, `2` pan angle, `3` pitch, `4` another quantity, `5`/`6` another modulator), `byte3` the wave shape, the u16 at `+6` the amplitude, the word at `+0xc` the phase step (one cycle is `0x8000000`). Read in full and run: [handler-modulators.md](handler-modulators.md) |
| `0x1b` | `0x8134f678` | `Scream_OpRandomPitchbend` | 90 | Draws the handler's bend within the low operand byte's percent and re-pitches the voices it has keyed, [handler-modulators.md](handler-modulators.md) |
| `0x23` | `0x8134fc16` | `Scream_OpMarker` | 85 | A no-op returning zero |
| `0x24` | `0x8134fc58` | `Scream_OpGoto` | 88 | Scans the cue's commands for a marker whose **low operand byte** equals its own (`*param_3`), refuses a ninth goto in one tick (`DAT_819d975c < 9`), no marker ends the cue. Pulse and HD compare operand byte 1 (the port's `marker_id`) |
| `0x29` | `0x813502fa` | `Scream_OpKeyOffVoices` | 88 | Keys off the handler's voices and its type-4 children (`FUN_81355dba`) |
| `0x2e` | `0x8134fe5c` | `Scream_OpGotoRandomMarker` | 88 | Logs `"Goto Random Marker Ex"`. Record `[first, last, mode, history]`: mode `0` picks `first + rand % (last - first + 1)` (`FUN_813b1410` is `mls`, a signed remainder), no history; modes `1` and `2` keep a ring of the last picks. Then the goto above |
| `0x15` | `0x8134eed2` | `Scream_OpLoopStart` | 88 | Logs `"Loop Start"`, returns zero |
| `0x16` | `0x8134ef14` | `Scream_OpLoopEnd` | 88 | Logs `"Loop End"`, scans back for `0x15`; returns `1` only when run twice in a tick (flag `0x40`) |
| `0x30` | `0x8134f1b4` | ("Random Play Ex") | 85 | An alternate group: the operand is a parameter offset to `[count, stride, mode, history]`; mode 0 draws uniformly, 1 avoids a recent pick, then `pick * stride` and the repeat of `0x19`; `.COLLISIONS_1`'s children use it |
| `0x1c` | `0x8134f748` | `Scream_OpSetPitchbend` | 88 | Logs `"Set Pitchbend"`; the low operand byte over 127 (128 if negative), clamped to `-1..1` |
| `0x22` | `0x8134fb50` | `Scream_OpGuard` | 88 | Logs `"Test Register"`; `[variable, mode, immediate]` from the low byte up, a negative variable a global, mode `0` skips when `immediate <= value`, `1` when unequal, `2` when `value <= immediate`, `3` when equal |
| master tick | `0x81354b74` | `Scream_RunMasterTicks` | 82 | Accumulates the frames rendered (`DAT_819da2fc`) and runs one tick per `48000 / (240 * m)` frames, `m` = `DAT_8153bc9c`, initialised `1.0` in `FUN_8134af2c` (SCREAM 7.0.29) and written nowhere else; its other reader `FUN_8135718a` is the pitch scale. **240 Hz, read not run** |

The handlers are read correctly. This page first tied them to `321_NGP` and `Go_NGP`, but it had resolved those two names to the wrong cues (`+8`, the bucket); the real cues 70 and 68 use only key-ons, markers, gotos and `0x22`. `0x04` and `0x29` belong to `PLASMA` (`Weapons_NGP.bnk` cue 2).

## The held lock tone (2026-12-13)

`~NGP_MissileLock` (`Weapons_NGP.bnk` cue 63) is the loop `0x15, 0x22(var0 == 0), 0x1c +0 (delay 50),
0x22(var0 == 1), 0x1c +6 (delay 15), 0x01, 0x01, 0x29 (delay 30), 0x16`, run by the handlers above.
The port runs it on a `Runner` with `WalkModel::vita` (`oag_formats::sblk::runner`), the seek/lock state
as variable 0 as HD's `HudSight_UpdateTone` writes it (**inherited from HD**, the Vita writer unread).

## What the port plays (2048)

| Race | Before the correction | Now |
| --- | --- | --- |
| a named mode (race box, free play) | `ready` the 0.87 s cue also named `rockets`, `HBEAT` the 0.94 s Eliminator call, `go` cue 24 | `ready` (cue 0 into `321_GO`: the 3.00 s pair at tick 91), `HBEAT` (the three beat groups from tick 91) and `go` (cue 3: the 5.14 s pair at tick 271), as timelines on the 240 Hz tick |
| a campaign event (`load_event`) | `Go_NGP` bucket cue 44 (four 1.8 to 2.7 s clips), no `ready` | `321_NGP` as `ready` (three groups of centre voice plus a 90/270 pair at 125, 330, 535 ticks after the cue starts, tick 91) and `Go_NGP` as `go` (the pair 100 ticks after tick 271); no start beat |
| a free-play Zone race | silent: `speech_zone_NGP.bnk` did not parse | `ready` (14 voices: two at tick 91, then three beat groups), `HBEAT` (12 voices) and `go` (6 voices at tick 271), from the Zone bank ("The Zone bank") |

- **The event pair plays (2026-11-02, lane `event-countdown-2048`).** Both cues pan a pair to 90 and 270
  degrees. 90 is `a' = 180`, the first angle of the rear branch of `Scream_PanVolumePair`, which reads table entry 0
  with the pair swapped and one term negated: hard right, with a phase flip on a lone voice that is inaudible
  (the other voice of the pair is on the left channel). `oag_audio::spatial::pan_of_angle_to_rear_edge` adds
  exactly that angle (90) to `pan_of_angle` and nothing else; it is asked for only by the countdown cues
  (`Layer::rear_edge`), so no other cue's rear voice starts playing. Confidence 80 for the position (decompile of
  the branch, plus the table); the sign bookkeeping was not chased (it reads the previous frame's output signs).
  `321_NGP` has **no** LFO or looping voices (that was the retracted `PLASMA` reading), so no modulator is needed.
  Pinned by `a_campaign_event_plays_its_pair_panned_as_the_original_pans_it`: 9 voices on 125, 330 and 535 ticks
  for `321_NGP`, `Go_NGP`'s pair at tick 100 with the 90 voice silent on the left and the 270 voice silent on the
  right.
- **The split** is `oag_title::CountdownEvent` on `oag_2048::race::COUNTDOWN_VOICE`; `load_event` calls
  `Banks::use_event_start`, which swaps the event pair in for the named one. Multiplayer events (also CRC ids
  in the original) are not distinguished: a 2048 multiplayer race plays the named pair.
- **Timing is Pulse's, chosen, not measured** (`origin: Chosen`): `ready` at tick 91, `go` at tick 271. The
  corrected `ready` is a 3.00 s pair, which ends exactly on `go` 180 ticks (3.0 s) later; that agrees with
  the spacing but does not measure it.
- **Pinned by** `crates/raceplay/tests/vita_2048_countdown_ground_truth.rs` (`the_start_names_resolve_to_the_cues_the_original_returns`
  fails on the old reader: `ready` resolved to cue 21).

## The Zone bank (2026-12-21)

A free-play Zone race reads `ready`, `HBEAT` and `go` from `speech_zone_NGP.bnk`, whose waveforms are
16-bit PCM behind the pool of stream names ([2048-audio.md](../../../formats/2048-audio.md)). Its lists
are authored unlike `speech.bnk`'s: **no jump**, so `321_GO` keys two 3.00 s voices at tick 0 and the
three beat groups of pairs, and `go` keys its three pairs at once; `HBEAT` has twelve voices for ten.
The port plays them as authored, at the named pair's ticks (`ready` 91, `go` 271, **inherited from
Pulse, chosen**). Not heard or captured from a running 2048; confidence 75 that the whole list sounds as
authored. `HBEAT_GO` and `HBEAT_ZCHANGE` are in the bank and have no read call site, so are not played.
Pinned by `a_free_play_zone_race_counts_in_from_the_streamed_zone_bank`.

## Omega

**Checked, differs, 2026-11-02** (the playable media is in the correction below). Omega's banks are Audiokinetic Wwise, not `SBlk`: `speech.bnk` is a
32-byte `BKHD` header (version 118), its audio lives in `.wem` files, and the cue names are Wwise events. Its
executable carries `_321_NGP` and `Go_NGP` (and `HBEAT_ZCHANGE`, not `HBEAT`) as event names and no `ready` or
`go`. The race-state setter `FUN_012993b0` (state 1) posts `_321_NGP` through `FUN_0173ac30` for every mode but
the demo (`DAT_01f999e4 != 2`), plus `RACE_Combat_Start` in modes 8 and 0x14 or for combat flags, and the
countdown's end `FUN_0129a360` posts `Go_NGP`, then `Ship_Gear_up_PirProto`, on the same condition. **So Omega
has no `< 0x17` split in these two functions: it plays the NGP pair on every non-demo mode.** Confidence 80
(decompile, no capture).

**Corrected 2026-11-02: the events exist under their full names.** The executable does not post the bare cue:
it posts `<cue>[_PC]__<bank>` with the bank of the slot the cue plays in, here `Weapons_NGP`, so the events are
`_321_NGP__Weapons_NGP` (243270081) and `Go_NGP__Weapons_NGP` (744083536), both defined in
`English(US)/Weapons_NGP.bnk`, which the sound manager loads at boot (confidence 88;
[ps4-omega-eu/wwise-sound.md](../ps4-omega-eu/wwise-sound.md#the-countdown-end-to-end-confidence-88)). The bare names are
still no event in any bank (`crates/raceplay/tests/omega_countdown_ground_truth.rs`); the suffixed ones resolve
to media (`crates/formats/tests/wwise_ground_truth.rs`, `posted_events_resolve`). What follows was written
before this was known: "nothing to play" and "the voice is not on any archive we hold" are wrong, and the port
now plays both events (`oag_omega::race::COUNTDOWN_VOICE`, [wwise-sound.md](../ps4-omega-eu/wwise-sound.md)).

**What the port does:** `oag_omega::race::COUNTDOWN_VOICE` lends Pulse's `ready` and `go` from `speech.bnk`; that bank is
the Wwise stub the `SBlk` reader refuses ("unsupported bank version 1145588546"), so the load report reads
`sfx: ready not loaded` and the start is **silent**. The field stays (chosen, not measured) because the `Go` cue
event times the song's start (`now_playing_ground_truth::omega_inherits_hds_start_and_holds_the_song_for_go`;
setting it `None` fails that test). A report of wrong cues on Omega is therefore not from our start
voice (we play none there). A 360-tick Omega race in ours raises exactly two cues, `Ready` at tick 91 and `Go` at
tick 271, and neither has a loaded voice; no other cue is raised in the first six seconds, so what
is heard in play is the song (held for `Go`) or the original's own Wwise voice remembered. **Measure result:** the
original posts events `_321_NGP` and `Go_NGP` (Wwise ids `0923e3fa` and `24a19095`, FNV-1 of the lower-cased
name); no bank of `data00` or `data08` defines them, so the voice is not on any archive we hold. Ready to wire
the day a bank defining them is found (read recipe: `Library::resolve_event(id)`, [wwise.md](../../../formats/wwise.md)).
