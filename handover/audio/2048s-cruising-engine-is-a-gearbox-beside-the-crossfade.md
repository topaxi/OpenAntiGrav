---
status: re-first
titles: [2048]
updated: 2026-12-04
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
- **2048's other cues read HD's banks.** `SOUND_BANKS` points `weapons`, `speech` and `ship` at `weapons.bnk`, `speech.bnk` and `shipHD.bnk` ("chosen" by an earlier lane). Hashing every lookup turned those cues on (42 not loading to 6) and, in play, produced noise and a perfect-lap announcement mid-lap (maintainer, 2026-10-05), so the hash was scoped back to the crossfade engine and they are silent again. Turning them on needs, per cue, the bank the original reads and the trigger, measured; start from which cue the perfect-lap announcement was and what fired it. `Weapons_NGP.bnk`, `Speech_NGP.bnk` and `Ship_NGP.bnk` are the 2048-named banks, with names like `NGP_PICKUP_Missile`.
- **Banks that do not parse**: `speech_zone_NGP.bnk`, `speech_fe_NGP.bnk`, `Speech_NGP.bnk` (the waveform section is not whole PS-ADPCM blocks) and the eight `env_*` banks (section framing).
- **Which circuit takes which ship bank.** `FUN_8121bce2`'s selection field `+400` picks `Ship_NGP.bnk` or `Ship_NGP_Zone.bnk`; this port picks by Zone or not.
- Nothing is heard against a Vita3K capture.

## Next Steps

1. Read the flap action off the control-scheme table (the other presets and the writer of the per-player copy) and `+0x260` for `Land_antigrav`; Vita3K can press `l1`/`r1`/`square` and listen to which cue fires.
2. Capture channel 4 and the class word on Vita3K (a watchpoint on `ship+0x6098`) to turn the two chosen terms into measured ones.
3. Move the 2048 `SoundBanks` to the NGP banks and their cue names.
