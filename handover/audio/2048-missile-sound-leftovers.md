---
status: re-first
titles: [2048]
updated: 2026-12-15
summary: "2048 weapon lists play every voice they key, but eight cues stop at 0x1b or 0x04, and each site's emitter (perspective) is HD's table"
size: M (60)
difficulty: hard (60)
---

# 2048 weapon cue lists: what is left

[2048-audio.md](../../docs/formats/2048-audio.md) ("Weapon cues' voices") covers what landed: every list that
keys several voices plays them, a held loop holds them all, `~SHURIKENTRAVEL` runs its list.

## Open

- **Which emitter each weapon site posts on.** The perspective (cue variable 2) is HD's table
  (`CueTables::variables`), inherited; the Vita writer is the craft emitter's per-frame word
  (`gearbox.md`), but the first argument of each launcher's `Sound_PostCue` is unread. It decides
  whether the Cannon, Turbo, Rocket and the others play the 30/330 chase pair for the player and
  one centred voice for the rest.
- **`0x1b` after a key-on** (`NGP_Absorb`, `NGP_PlasmaHitShip`, `ROCKEXPLWALL`, `CANNONEXPLSHIP`, `QUAKEHIT`):
  the Vita handler is unread; HD's re-pitches the voices already keyed. These play one waveform.
- **`0x04` modulator** (`~SHIELD`, `NGP_LEACH`, `~NGP_LEACHATTACH`): `Scream_OpLfo` is read
  (`countdown-voice.md`), the mixer has no modulator. These play one waveform.
- **`QuakeLaunch` is the hot one**: three voices at 0 degrees, limiter gain 0.365 alone, 0.351 in a race
  (the Missile's stacking once reached 0.357). It is authored and stays. The limiter holds every other sound
  down for 873 ms (gain under 0.7, at least 3.1 dB, 7.5 to 9.1 dB at the deepest point), over the 150 ms bar.

## Next Steps

0. Limit `QuakeLaunch`'s own voices before they reach the mix, so the quake no longer pulls the engine and music down for 873 ms (a lane the lead decides).
1. Read the first argument of each weapon launcher's `Sound_PostCue` (weapon-cue-sites.md's call sites) for the emitter; compare its `+0x94` writes.
2. Read the Vita `0x1b` handler (`countdown-voice.md`'s table) and, if it re-pitches like HD's, enable that branch under `vita`.
3. A modulator in the mixer (volume, pan, pitch), then the `0x04` cues.
