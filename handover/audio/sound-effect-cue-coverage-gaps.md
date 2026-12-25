---
status: re-first
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-24
summary: "Flat-picked cues (travel loops, emitters, 0x04 LFO), no live cue checks, unread Pure/HD call sites, nobody has listened"
---

# Sound effect cues: what is still sampled, unread or unheard

Evidence: [psp-audio.md](../../docs/formats/psp-audio.md#a-cue-can-be-a-sequence-and-zone_n-is-one),
[sound.md](../../docs/ghidra/functions/psp-pulse-usa/sound.md#the-master-tick-and-the-delay-word-2026-09-29),
the Pulse weapon pages (`missile.md`, `shuriken.md`, `cannon-quake-leachbeam.md`, `rocket-visuals.md`,
`autopilot.md`, `roll-boost.md`) and Pure's `rocket-and-collision-fx.md`, `shield-sound.md`,
`dry-play-cues.md`, `exhaust-sound.md`, `lockon-sound.md`,
[`blowup-sound-open.md`](../../docs/ghidra/functions/psp-pure-usa/blowup-sound-open.md).
Each cue's confidence is on its `Cue` variant in `crates/sound/src/sfx/cue.rs`.

## Open

Played differently from the original:

- **`0x04` (LFO) is not modelled for Pulse** and alone blocks about 30 cues. The mixer has the
  engine (`Mixer::start_modulator`, `oag_sound::sfx::modulated`); Pulse's law is unread (callees
  `FUN_08996a90`, `FUN_08996ba8`), and HD's and 2048's differ from each other
  ([handler-modulators.md](../../docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md)).
- **Travel loops are flat-picked.** `~QUAKETRAVEL` authors two loops at 30 and 330 degrees (the second
  bent 2 semitones); `TravelVoices::follow` plays one, centred. The original also opens up to two
  voices across a road join (ours one, chosen).
- **Also flat:** the ZM `~ENGINE` (nine loops at tick 0) and every circuit emitter in `sfx::track`
  (route it through `layers::timelines`); Pure and 2048 keep the flat pick (tick unmeasured).
- Pulse gotos are off (`follows_gotos` is false for `Psp`): turn them on and re-census the
  `0x22`/`0x23`/`0x24` blocked cues. Rear-half pan angles fall back to the flat pick.

Unconfirmed or unread:

- **Zone word order and timing** were never checked live; PS2 is lent the PSP tick (chosen). The
  composite volume law is a decompile read (75).
- **Pure `Blowup` call site is not found** (routes on `blowup-sound-open.md`). HD has no `Blowup`
  trigger, and HD's call sites for the other Pulse-read cues are unread, so they play on a bet (50).
  Pure's gate for `Disengaging`'s threshold, `Shield`'s condition and `Engine`'s per-tick write is
  unread; its confirmed cues are decompile only (78 to 82).
- **Roll `TURBO`** on Pure, HD, Omega and 2048 is Pulse's, unread there.
- Whether an opponent's Quake or Shuriken launch uses the same call and volume is unread.
- **Nothing here has been listened to by a person.**

## Next Steps

1. Live check on PPSSPP: break on `Scream_KeyOnVoice` (`0x0899456c`), cross zone 6, log the descriptor
   and the tick at `0x08ac35e0`. Expect ZONE at 0, the number at 105, CLEAR at 255 ticks, each
   doubled 10 ticks later.
2. Read Pulse's `0x04` law.
3. Listen to the Missile fuse ending (`SHURIKENEXPL`) against a PPSSPP capture; the pointer cell is
   `0x08a7c950`.
4. Route `~QUAKETRAVEL` and the track emitters through the layered path.
