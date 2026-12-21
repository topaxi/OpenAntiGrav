# 2048's crossfade system and the SCREAM name hash

2026-10-05, lane `v2048-engine`. Program `/2048/eboot-vita-2048-eu-v104.elf`
(v1.04). The format side is [`2048-xfx.md`](../../../formats/2048-xfx.md); HD's
twin of this code is [`xfade.md`](../ps3-hdfury-eu/xfade.md). Nothing here was
run: it is static reading, corroborated by the data (the hash against 32 names,
the bank choice against every layer of the 23 tables).

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8125e5d0` | `XFadeSystem_AddCrossFader` | 90 |
| `0x8125ed5a` | `XFadeSystem_SetInput` | 82 |
| `0x8125e03c` | `XFadeSystem_UpdateChannels` | 72 |
| `0x8125d61e` | `XFadeSystem_UpdateLayers` | 72 |
| `0x8125d4b6` | `XFadeSystem_StartLayer` | 68 |
| `0x81263f6c` | `XFadeShip_GetTeamTable` | 80 |
| `0x81264056` | `XFadeShip_InitSystem` | 72 |
| `0x811cb9ac` | `Ship_UpdateEngineCrossfade` | 72 |
| `0x812cd154` | `ShipTeam_UpdateEngineCrossfade` | 68 |
| `0x81352b9c` | `Scream_FindCueByName` | 85 |
| `0x8134bb9e` | `Scream_StartCueByIndex` | 72 |
| `0x8134bca8` | `Scream_StartCueByName` | 72 |
| `0x8135718a` | `Scream_ComputePitchRatio` | 85 |
| `0x811c082a` | `Ship_UpdateLean` | 90 |
| `0x8100160a` | `SpeedClass_FromName` | 85 |

Below 70 the name carries `_q` in Ghidra; the rows in `names.tsv` are the bare
names.

## `XFadeSystem_AddCrossFader` (90)

`XFDX`, then `*(u32 *)(file + 4) & 0xffffff == 0x60000` (the platform byte is not
tested here, where HD's tests it), then the element and controller counts
against `DAT_818c3d04` / `DAT_818c3d08`, the system's maximum elements and
controllers per handle. The system is created by `FUN_8125eea4(sys, 8, 0x20, 5,
0x30)` inside `XFadeShip_InitSystem`: eight handles, `0x20` elements, **five
controllers**, `0x30` triggers. HD's call passes 4.

## `XFadeSystem_SetInput` (82)

`inputs[channel] = value * channel[+0x50] + (short)channel[+0x54] * 0x10000`,
HD's law word for word.

## `XFadeSystem_StartLayer` (68) and the kinds

`*(i8 *)layer` selects: `<= 0` (kind 0) plays a cue: `layer[1] == 0` (an empty
name) calls `Scream_StartCueByIndex(bank, (short)layer[+0x18], ...)`, otherwise
`Scream_StartCueByName(bank, layer + 1, ...)`. `1` calls a registered stream
callback or logs "Attempt to start a stream, but not callback is registered".
`XFadeSystem_UpdateLayers` handles `2` (`< 3`): `element[layer[+0x12]] + 8 =
gain`, `+ 0x34 = pitch offset`, no voice. That is the modulator (72).

## The name hash (85)

`Scream_FindCueByName`: `h = 0; for each byte: h = h * 0x1000193 ^ (signed char)b`,
then the table search `FUN_813529f2`. Confidence 85 for the function, 95 for the
hash itself: 32 names (the HD-era layer names and the weapons bank's `ABSORB`,
`~SHIELD`) land on records in `shipHD.bnk`, `Ship_NGP_Zone.bnk` and
`Weapons_NGP.bnk` whose cue is the one the tables expect. `Scream_StartCueByIndex`
refuses a cue index at or past the bank's `cue_count` (`+0x16`).

## The table names (80)

`XFadeShip_GetTeamTable(sound, team_name)`: the key is the CRC-32 (table at
`0x81521238`, seed `0xffffffff`, no final xor) of the team record's name string,
over a 24-entry cache at `0x818c4920`. A miss formats
`data/audio/sound/xfship_%s.xfx` (`xfship_det.xfx` when the mode id
`DAT_8153fd24` is `0xe`; `xfship_ZONE_%s.xfx` in Zone), loads it, and **falls back
to `xfship_feisar.xfx`** when the file is absent. The team name is the record's
own, so a livery directory never reaches it.

## The ship classes (72, 68)

`FUN_811b8806` (`"%s HANDLING STATS"`, `Backend/Ships/Ship.cpp`) constructs the
base class, vtable `0x81511d00`, whose update slot is `Ship_UpdateEngineCrossfade`
(four `SetInput` calls, channels 0 to 3). Five vtables (`0x815166e4`,
`0x815167f8`, `0x815168d8`, `0x815169f0`, `0x81516ad0`) carry
`ShipTeam_UpdateEngineCrossfade` instead (five `SetInput` calls, channels 0 to
4); it compares the team name against `Feisar2048`, `Qirex2048`,
`AG_Systems2048`, `Auricom2048`, `Piranha2048`. The laws are in
[2048-xfx.md](../../../formats/2048-xfx.md#the-per-tick-law).

## A layer keys every voice (2026-12-21)

A kind-0 layer is one cue, so `XFadeSystem_StartLayer` starts every voice its list keys, not one
waveform. **The cue variables are all zero (confidence 80, static):** `StartLayer` passes a zeroed
`0xb8` parameter block; `XFadeSystem_UpdateLayers` writes variables (`FUN_8134b4a8`) only from the
element bytes `+0x24` to `+0x2f`, which `XFadeSystem_AddCrossFader` sets to `-1`, and no 2048 table
sets the layer's `+0x15` (channel into variable).

A walk of every kind-0 layer of the 23 tables at variables zero, by bank:

| Layers | Voices |
| --- | --- |
| `Ship_NGP.bnk` `~ShipWind` (cue 74, on channel 1) | one waveform twice, 90 and 270 degrees, the second 6 ticks late |
| `Ship_NGP.bnk` `~stress_1` (cue 5, on channel 4) | one waveform twice, both at 0, the same tick (byte-identical descriptors) |
| `Ship_NGP.bnk`, every other layer | one |
| `Ship_NGP_Zone.bnk`, every layer | a pair: 270/90 (some 1 or 2 ticks apart), 120/240, or `~afterburner` 150/210 |
| the 240 gearbox band cues ([gearbox.md](gearbox.md)) | one |

The Zone layers guard on variable 2: at `1` they key 30/330, at `2` one centred voice.

**An identical key is not merged (confidence 85, static).** The `0x01` handler (`FUN_8134e77e`)
starts a voice for its own command and compares it with no voice already sounding. The allocator it
calls (`FUN_81355594`) takes a free channel, or steals by priority and then age; it never matches on
waveform, pitch or pan, and a handler cannot steal its own voices (`voice + 0x28` against the
handler). So `~stress_1`'s two identical commands (207, 208) sound together, 6 dB above one.

**Instance limits** ([cue-instance-limit.md](cue-instance-limit.md)) are counted per play of a cue,
not per voice, so a pair adds no copy. Ordinary layers allow 8, which a grid of `MAX_SHIPS` (8) does
not pass (`~stress_1` has no limit). Most Zone layers allow 2 (`~afterburner` 8), and AG Systems'
Zone table plays cue 17 on two layers: a solo Zone craft stays within it, a second Zone craft would
not. The port's crossfade asks them. **A cut layer restarts in the original** (confidence 70, static):
every Zone layer carries flag bit `0x80000`, and `XFadeSystem_UpdateLayers` zeroes a finished handle
and starts it again, which with more than two Zone craft would cut and restart every update. The
original races Zone alone; this port's multiplayer Zone does not, so here a cut layer stays down
while its cue is full (**chosen, not measured**).

**The `~ZONE_<team>_*` pairs are not a crossfade layer.** The Zone ship class posts them
([gearbox.md](gearbox.md#the-zone-pair)). No 2048 crossfade table reaches `~ABRes*` (which key pairs
in the Zone bank) or a `~Jet_*` name.

**Two ordinary layers are silent whatever the voice count.** `~ShipWind`'s gain is `0` at channel 1
`0`, and the original writes channels 1 to 3 as `0`. `~stress_1`'s gain is `0` below channel 4
`288`, a lean of 4.1. The filter's target is the stick (times the title's `shipAmount`, about 1 to
1.4) plus at most 0.5 of air brake, so the port's lean stays near 2 (read off the law, not logged);
whether the original's channel 4 reaches 288 is unmeasured. A 60 s single race renders byte-identical with and without this.

In the port: `oag_sound::sfx`'s `xfade.rs` (`loop_voices`) holds every voice of a version 5 bank's
layer, each panned by its angle folded to the two ears (as the other 2048 cues are) and started
after its ticks. PS3 layers keep their first waveform, unread here. Pinned by
`sfx_xfade_2048_ground_truth::every_team_table_loads_with_its_looping_layers_in_both_modes` and
`sfx::xfade::tests::a_paired_layer_plays_both_voices_each_on_its_own_side`.

Offline, a seeded 60 s Zone event (`--event "2048 - Event 3-2" --autopilot --seed 1`) before and
after: left RMS 0.2015 to 0.2049, right 0.2084 to 0.2084, peak 0.950 both (the limiter's ceiling),
deepest limiter gain 0.449 to 0.441, limited frames 285,688 to 323,923 of 2,880,000. Not heard
against a running original.

**Omega: checked, differs.** Its engine crossfade is Wwise game parameters
([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)), with no `SBlk` cue to walk.

## The bank loader (72)

`FUN_8121bce2` (a race's audio setup) stores, in `DAT_818c4de0` (the ship bank
every `Scream_Start*` in the ship code reads), `Ship_NGP.bnk` (`0x814a92a4`),
`Ship_NGP_Zone.bnk` (`0x814a9390`) or `ShipHD.bnk` (`0x814a93dc`), by a selection
object's field `+400` (0 to 4) and, with no selection, by the mode id
(8/0x14, 0xd/0x15, 0xe). The branch a base circuit takes is unread.

## What is not recovered

The class word of a Zone race. Channel 4's source (`Ship_UpdateLean`) and the class
word's writer are in
[2048-xfx.md](../../../formats/2048-xfx.md#the-per-tick-law), and the pitch word
(`Scream_ComputePitchRatio`) is on [gearbox.md](gearbox.md#gains-and-pitch). The gear state machine that plays the `~Ship<N>_*` cues is on
[gearbox.md](gearbox.md).
