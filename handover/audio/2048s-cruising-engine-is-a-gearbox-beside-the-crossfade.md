---
status: re-first
titles: [2048]
updated: 2026-12-12
summary: "Gearbox plays beside the crossfade; flaps and Land_antigrav triggers, channel 4's source and a Vita3K listen open"
difficulty: medium (35)
---

# 2048's engine: what is left beside the crossfade and gearbox

The crossfade ([2048-xfx.md](../../docs/formats/2048-xfx.md)) and, since 2026-12-04, the gearbox ([gearbox.md](../../docs/ghidra/functions/vita-2048-eu-v104/gearbox.md), `oag_sound::sfx`'s `gearbox.rs`) both play. The cue count: 240 band cues (48 per team) plus 5 one-shots load; `Ship_Gear` starts nothing (its child records are null).

## Open

- **`flaps_l`/`flaps_r` and `Land_antigrav` are not wired.** The flap cues follow a pad button of the control-scheme table (`FUN_811a1206`, entries `10`/`11` play both, `5`/`6` one each, unbound in the table read); which action that is on the default scheme is unsettled. `Land_antigrav` and the cut at `+0x76b8` depend on `*(ship[0x1590] + 0x260)`, unread.
- **The reverse cut** (velocity along forward below `-5` zeroes the player's pedal) and the flag at `+0x76b9` are not ported.
- **The voice word `+4 = -0.2 * x`** is unread; the gains move on the throttle (writer of `+0x6098` unfound) and the level is the crossfade engine's: chosen.
- **The opponents' pedal is this port's throttle**, as the player's. The original starts the band voices for every ship; its AI's `+0x6098` is unread.
- **Channel 4's source and the class word.** `ship[+0x6098]` (what `70 * x` feeds channel 4) and the writer of `DAT_8153fd18` (the 1.25/1.15/0.95/0.8 factor on channel 0) are unfound. The port feeds the throttle and holds the factor at 1.0, both labelled chosen.
- **2048's `ship` and `speech` cues still read HD's banks** (`shipHD.bnk`, `speech.bnk`, chosen): `Ship_NGP.bnk` parses but which cue a collision plays is unread; the `Speech_NGP` banks do not parse. The weapon cues moved to `Weapons_NGP.bnk` ([2048-audio.md](../../docs/formats/2048-audio.md), "Weapon cues"); open there: `PLASMAHITWALL`'s trailing-space literal, `MISSILEEXPWALL`/`MISSILEEXPSHIP` (no cue in the bank), 2048's own call sites (read on Omega's), and the HUD-bank and explosion cues.
- **Banks that do not parse**: `speech_zone_NGP.bnk`, `speech_fe_NGP.bnk`, `Speech_NGP.bnk` (the waveform section is not whole PS-ADPCM blocks) and the eight `env_*` banks (section framing).
- **Which circuit takes which ship bank.** `FUN_8121bce2`'s selection field `+400` picks `Ship_NGP.bnk` or `Ship_NGP_Zone.bnk`; this port picks by Zone or not.
- Nothing is heard against a Vita3K capture.

## Next Steps

1. Read the flap action off the control-scheme table (the other presets and the writer of the per-player copy) and `+0x260` for `Land_antigrav`; Vita3K can press `l1`/`r1`/`square` and listen to which cue fires.
2. Capture channel 4 and the class word on Vita3K (a watchpoint on `ship+0x6098`) to turn the two chosen terms into measured ones.
3. Move `ship` to `Ship_NGP.bnk`/`Ship_NGP_Zone.bnk` once the collision cue's choice is read; `speech` waits on a reader for the `Speech_NGP` stream pools.
