---
status: re-first
titles: [2048]
updated: 2026-12-16
summary: "2048: which emitter most weapon cues post on is still HD's table, and authored volumes are squared where the game is linear"
size: M (60)
difficulty: hard (60)
---

# 2048 weapon cue lists: what is left

[2048-audio.md](../../docs/formats/2048-audio.md) ("Weapon cues' voices") covers what landed: every list plays every voice it
keys, with the `0x1b` bends and `0x04` modulators
([handler-modulators.md](../../docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md)).

## Open

- **Which emitter each weapon site posts on.** The perspective (cue variable 2) is HD's table
  (`CueTables::variables`), inherited; the Vita writer is the craft emitter's per-frame word
  (`gearbox.md`), but the first argument of most launchers' `Sound_PostCue` is unread. It decides
  whether the Cannon, Turbo, Rocket and the others play the 30/330 chase pair for the player and
  one centred voice for the rest. Read so far: `ABSORB` (none, so 0), `~NGP_LEACHATTACH` (the beam's, so 0), `~SHIELD` (the craft's).
- **2048's authored volumes are too quiet.** Its chain multiplies a voice's level straight into the mix
  (`handler-modulators.md`, "0x04": 88); the port squares it (`Sound::pan_volume_gain`, the PSP's curve) on
  every 2048 cue. Fixing it moves the whole title's balance, so it wants its own lane and a look at the -4 dB trim.
- **NGS between two commits** (every 512 frames): whether a level, pan or pitch step is ramped is unread. The
  port steps a modulator 120 times a second with no ramp, which a 27-semitone pitch sweep (`NGP_LEACH`) could show.
- **The Quake still costs the mix**: the group limiter (ceiling 0.85, chosen) holds each walked cue to one voice's level, but a Quake launch still keeps the master limiter under 0.7 gain for about 416 ms in a race (77 ms before the lane). A lower ceiling costs the cue's RMS. `ROCKEXPLWALL` adds to it under constant Rocket fire (frames under 0.5 gain 49,071 to 92,462 in 10 s).

## Next Steps

1. Read the first argument of each weapon launcher's `Sound_PostCue` (weapon-cue-sites.md's call sites) for the emitter; compare its `+0x94` writes.
2. Give 2048's banks a linear level law and measure the mix before and after.
