---
status: re-first
titles: [2048]
updated: 2026-12-15
summary: "Gearbox plays beside the crossfade; flaps and Land_antigrav triggers, Omega's engine and a Vita3K listen open"
difficulty: medium (35)
---

# 2048's engine: what is left beside the crossfade and gearbox

The crossfade ([2048-xfx.md](../../docs/formats/2048-xfx.md)) and, since 2026-12-04, the gearbox ([gearbox.md](../../docs/ghidra/functions/vita-2048-eu-v104/gearbox.md), `oag_sound::sfx`'s `gearbox.rs`) both play. 240 band cues (48 per team) and all 6 one-shots load, `Ship_Gear` included. The engine follows the steer lean and the race's class, both read.

## Open

- **After a resume the circuit's ambience and the crossfade's loops start from sample zero** (the ambience by design, the loops by the rebuild); with the ambience on the post-resume level reads 0.943 to 1.018 of the unpaused one in 40 to 100 tick windows, with it off 1.000. Only the gearbox's pair and draws are kept. `SfxVoices::rng`, which draws the cues' alternates, is reseeded on every resume on every title (the gearbox's own is kept now); carrying it moves Pulse and HD's alternates after a pause, so it was left.
- **A seek starts every box in gear 1** (chosen, not measured). The real gear comes from the time since the craft last stood still; a better seed would replay the box over the authored pair lengths from the race's start, which needs the craft's speed history, not a state frame.

- **`flaps_l`/`flaps_r` and `Land_antigrav` are not wired.** The flap cues follow a pad button of the control-scheme table (`FUN_811a1206`, entries `10`/`11` play both, `5`/`6` one each, unbound in the table read); which action that is on the default scheme is unsettled. `Land_antigrav` and the cut at `+0x76b8` depend on `*(ship[0x1590] + 0x260)`, unread.
- **The reverse cut** (velocity along forward below `-5` zeroes the player's pedal) and the flag at `+0x76b9` are not ported.
- **Chosen terms left:** the level of the band voices and one-shots is the crossfade engine's, and the gains step at half of the original's 0.05 a 60 Hz tick (2048 at 30 updates a second). The doppler term on the band voices is not ported.
- **Omega's engine is silent in ours** and its function is now read: the same gearbox, lean and class factor, with five Wwise game parameters for the crossfade ([wwise-cues.md](../../docs/ghidra/functions/ps4-omega-eu/wwise-cues.md), "The engine's update"). `Ship_Gear` is not posted there.
- **2048's `ship` and `speech` cues still read HD's banks** (`shipHD.bnk`, `speech.bnk`, chosen): `Ship_NGP.bnk` parses but which cue a collision plays is unread; the `Speech_NGP` banks do not parse. The weapon cues moved to `Weapons_NGP.bnk` ([2048-audio.md](../../docs/formats/2048-audio.md), "Weapon cues"); open there: `PLASMAHITWALL`'s trailing-space literal, `MISSILEEXPWALL`/`MISSILEEXPSHIP` (no cue in the bank), 2048's own call sites (read on Omega's), and the HUD-bank and explosion cues.
- **Banks that do not parse**: `speech_zone_NGP.bnk`, `speech_fe_NGP.bnk`, `Speech_NGP.bnk` (the waveform section is not whole PS-ADPCM blocks) and the eight `env_*` banks (section framing).
- **Which circuit takes which ship bank.** `FUN_8121bce2`'s selection field `+400` picks `Ship_NGP.bnk` or `Ship_NGP_Zone.bnk`; this port picks by Zone or not.
- Nothing is heard against a Vita3K capture.

## Next Steps

1. Read the flap action off the control-scheme table (the other presets and the writer of the per-player copy) and `+0x260` for `Land_antigrav`; Vita3K can press `l1`/`r1`/`square` and listen to which cue fires.
2. Wire Omega's engine from the read inputs (`CONTROLLERID_VELOCITY`, `_THRUST`, `_TILT`, the band events).
3. Move `ship` to `Ship_NGP.bnk`/`Ship_NGP_Zone.bnk` once the collision cue's choice is read; `speech` waits on a reader for the `Speech_NGP` stream pools.
