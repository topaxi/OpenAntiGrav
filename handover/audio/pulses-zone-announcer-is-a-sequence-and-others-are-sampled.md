---
status: measure
titles: [pulse]
updated: 2026-09-30
summary: "Zone announcer word order and timing unconfirmed live; ZM ~ENGINE and circuit emitters still flat; Pure, HD, 2048 tick unmeasured"
---

# Pulse's Zone announcer is a sequence; a wider set of cues is still sampled instead of played

2026-09-29. The maintainer heard "clear" alone at zone 5 (other milestones: "zone" alone, or a bare number). **Cause found and fixed**: each `zone_N` cue is a timeline - child `ZONE`, the number, child `CLEAR` on authored delays, every word a left/right pair of one waveform at pan angles 30/330 - and `load_named_cue` flattened it to six leaves that `Announcer::pick` drew from at random. `oag_formats::sblk::timeline` now walks it and `oag_sound::sfx::compose` lays it down as one stereo `Bus::Speech` voice. Evidence, delay word, and the live-measured 258.4 Hz master tick: [psp-audio.md](../../docs/formats/psp-audio.md#a-cue-can-be-a-sequence-and-zone_n-is-one) and [sound.md](../../docs/ghidra/functions/psp-pulse-usa/sound.md#the-master-tick-and-the-delay-word-2026-09-29). Pulse has no class announcer, so the "voice stolen on the same tick" idea does not apply to it.

## Open

- **Still flat, listed**: the ZM `~ENGINE` (nine loops at tick 0, the engine law drives one voice); every circuit-authored emitter in `sfx::track` (one waveform picked, not routed); Pure, HD, 2048 (tick unmeasured). Blocking opcodes among the 177: `0x22`/`0x23`/`0x24` (90-96 each), `0x1a` 84, `0x29` 84, `0x04` LFO 75 (30 blocked by it alone), `0x15`/`0x16` 61. The runner now runs `0x15`/`0x16`/`0x1a`/`0x22` for a held cue; the static walk (`cue_timeline`) still reports them unread for the census.
- **Chosen, not measured**: a placed cue's pan is `sin(asin(emitter pan) + angle)` (front-half emitters only); delays round to an output frame; the bend law is linear in semitones across the descriptor range; PS2 lends the PSP tick. Not heard by a human yet: only the structure was checked (`crates/raceplay/tests/sfx_timeline_ground_truth.rs`).
- **Not confirmed live in the original**: the order and timing of the three words. The delay-word reading is from three decompiled functions and the tick rate is measured, but no breakpoint on `Scream_KeyOnVoice` while crossing zone 6 has been taken. The phase of the tick against the cue start (up to 3.9 ms) is taken as zero.
- **PS2 is lent the PSP's rate** (`SequenceTick::Psp` is per title; chosen, not measured, no confidence score). **Pure and 2048 keep the flat pick** (`SequenceTick::Unknown`).
- **Not heard by a human yet on HD**: structure only (`zone_announcer_ground_truth`, `sfx_timeline_ground_truth::hd_s_layered_cues_key_on_at_the_ps3_tick`). HD's ticks of one pass run back to back, so a cue starts on a 10.7 ms audio pass (the phase is taken as zero). Not chased: `FUN_006334a0` (a second `Scream_MasterTick` caller, returns 200), HD US, a live tick count inside a race, and whether the silent `c_CLEAR` exists to hold the announcer queue (`Sound_QueueAnnouncerCue`) busy for 1.17-1.46 s (hypothesis, no score).
- **Turn gotos on for Pulse and re-census** (`SequenceTick::follows_gotos` returns false for `Psp` only to keep Pulse audio unchanged in the lane that measured HD): the `0x22`/`0x23`/`0x24`-blocked Pulse cues (90-96 each) are the ones it could complete; guard `0x22` still blocks most.
- **The composite's volume**: per grain `scale * 2 * cue_volume^2 * sound_volume^2`, with a child taking its record's volume and its parent's scale. A child is 0.5 dB louder than the root key-on; read from `Scream_OpPlayChild`'s decompile, confidence 75, uncaptured.
- **Rear-half pan angles** (`a' >= 180` in `Scream_PanVolumePair`) are refused by `oag_audio::spatial::pan_of_angle`, so a cue with one falls back to the flat pick.

- **HD's `HBEAT_ZCHANGE`**: a probe of HD's `speech_zone.bnk` through `sound_names()` listed cue 42 `HBEAT_ZCHANGE`, while psp-audio.md says the bank names exactly 42 cues (0-41) and no such string. One reading is wrong (a different archive copy is one possibility); noted, not chased.

## Next Steps

1. Take the live check: break on `Scream_KeyOnVoice` (`0x0899456c`) in PPSSPP, cross zone 6, record the descriptor address and the tick counter at `0x08ac35e0` per hit. Expect ZONE at 0, the number at 105, CLEAR at 255 ticks, each doubled 10 ticks later.
2. ~~Model `0x15`/`0x16` so `~BLOWUP` re-keys~~ done 2026-09-30. Next: `0x04` (LFO, `Scream_OpConfigureLfo_q`, unread callees `FUN_08996a90`/`FUN_08996ba8`), which alone blocks 30 Pulse cues. The mixer has the engine for it since 2026-12-16 (`Mixer::start_modulator`, any law stepped on the list's clock, with `oag_sound::sfx::modulated` handing one per handler to the voices); what is missing is Pulse's own law, since HD's and 2048's differ from each other ([handler-modulators.md](../../docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md), "Against HD"). Then the track emitters: route `sfx::track` through `layers::timelines`.
3. ~~Measure HD's tick and read `c_CLEAR`'s goto.~~ Done 2026-09-29, see Open.
