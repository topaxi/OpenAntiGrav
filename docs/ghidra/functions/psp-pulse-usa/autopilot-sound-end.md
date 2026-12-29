# How the Autopilot's sound ends

**Binary:** `UCUS-98712`, Pulse PSP USA, read in Ghidra 2026-12-29; `SCES_547.48`, Pulse PS2 EU,
disassembled the same day with this project's small decoder. Static, no live run.

**The end is a handle stop, the same call as the [air brake's](air-brake-sound.md#what-stops-it),
so it plays the release.** `~AUTOPILOT` (cue 0 of `hud.bnk`, the same four commands on PSP EU,
PSP USA and PS2 EU) is `[key-on blip, key-on loop at 60 ticks, 0x2b, key-on release]`, and the stop
keys off the voices and runs what is behind the `0x2b`.

## The calls

| What | PSP USA | PS2 EU |
| --- | --- | --- |
| Open, `~AUTOPILOT` into the craft entity | `Ship_FireHeldWeapon` (`0x08844ae8`), `entity+0x58`, store at `0x08844c30` | `0x001539d8`, `entity+0xdc` |
| End, `Autopilot_Update` | `0x08861404` | `0x0016ca50` |
| Timer at or below 0: flag `0x800` cleared | `0x0886148c` | `0x0016cafc` |
| Stop of the handle | `jal 0x08991d94` at `0x0886149c` | `jal 0x00254f30` at `0x0016cb0c` |
| Handle zeroed | `0x088614a8` | `0x0016cb14` |

Confidence **90** for both. The PSP's only writers of `entity+0x58` as a handle are the craft's
constructor, the opener and `Autopilot_Update`. The PS2's other endings were not searched.

The PS2's names are packed into register constants: the halfwords of the one built at
`0x001539b0..d0` spell `~AUTOPILOT`, and `0x0016caa0..c8` spells `disengaging`, which is what
identifies `0x0016ca50` as its `Autopilot_Update`.

## Each ending

`Weapons_DispatchFire` calls `Autopilot_Update` for every craft whose flag `0x800` is set, with no
test of the craft's or the race's state in single player.

| Ending | Original (PSP) | Confidence | Ours, Pulse |
| --- | --- | --- | --- |
| Time runs out | handle stop: release | 90 | release |
| Player absorbs it (the only cancel, [autopilot.md](autopilot.md#absorb-cancels-it-fire-does-not-and-no-corner-holds-it-2026-10-26-autopilot-re)) | the timer is set to 0, so the next update: release | 90 | release |
| The craft is wrecked | `Ship_SetState` (`0x088443d0`) and the destructor stop other handles only; the timer runs on and releases at its end | 70, static | the same (code read): the timer counts on for a wrecked craft and releases at its end |
| The craft finishes | the timer keeps running (108 finished expiries live, [autopilot.md](autopilot.md)), release at its end | 80 | release, while the race is drawn |
| Pause | muted, not stopped; the timer does not run; on the resume the loop goes on ([pause-menu.md](../../../ui/pause-menu.md), "Sound", measured 2026-12-29) | 90 | the same on Pulse |
| End screens | the handler lives on, audible (voice volume `0x02bc` on `EndRace Rewards`), while the timer runs down, and ends with its release (measured 2026-12-29 with the timer raised to 400 s, so it outlasted the screens) | 80 | the same while the world runs on; where ours stands still (no line crossed) it is let go, so its release plays, on every title (chosen, not measured) |
| Race torn down or left | every handler is destroyed at once, no release: `InGame_Destruct` and `Race_CreateModeObject` reach `FUN_08992ea0` (quit and restart measured 2026-12-29, output at the floor) | 85 | stopped with no release |

`FUN_088629f8`, the race record's reset, clears the flag without touching the handle. It is a
race start, not an ending.

The live rows were each seen on one boot. PS2's pause, end screens and teardown were not read: ours plays the PSP's law on PS2 by lineage.

## HD/Fury, 2048, Omega

- **HD/Fury:** `~AUTOPILOT` is stopped by handle in `Autopilot_Update` and ours plays that; no
  held air brake cue is recovered for HD and ours plays none. Its pause is unread.
- **2048:** its air brake posts `flaps_l`/`flaps_r` on a press, not a held loop
  ([gearbox.md](../vita-2048-eu-v104/gearbox.md), "The flap cues"), and ours plays them; its
  `~AUTOPILOT` is wired; its pause on either is unread.
- **Omega:** `_AUTOPILOT` is held and ours holds it; no held air brake cue is recovered and ours
  plays none; its pause is unread.

## Pure

`UCUS-98612`: `Autopilot_Update` (`0x0884c794`, timer `+0x15c`, handle `entity+0xdc`) calls
`FUN_08835ea0`, which reaches `FUN_0883c3d8`: find the `0x2b`, run the commands behind it. So
Pure's original plays a release too (confidence 85: the stop code, and the same four command
words as Pulse's). Ours does the same: the Autopilot alone runs its list on Pure's measured tick
([sequencer-tick.md](../psp-pure-usa/sequencer-tick.md)).

## What ours does

`oag_sound::sfx` runs Pulse's `~AUTOPILOT` list as it plays (`Cue::plays_tail_on_psp`), and
`drive_autopilot` releases it when the Autopilot's level falls. The release is the third waveform
(the fourth command), 12,416 bytes of ADPCM. The flat load already decodes every waveform of the
cue and shares the samples, so it adds no sample memory.

The rejoin hand-back flies on the same timer, so its end plays the release as well.

Pinned by `crates/raceplay/tests/air_brake_sound_ground_truth.rs` on Pulse PSP EU, PSP USA and
PS2 EU and Pure PSP EU and USA.
