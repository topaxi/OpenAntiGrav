---
status: measure
titles: [pulse, hd]
updated: 2026-12-25
summary: "Deck HD Anulpha Pass holds 90; 3 slow seconds a minute and further frame-thread and submit levers left"
categories: [rendering, tooling]
---

# The Deck holds 90 on HD Anulpha Pass: what is left

Numbers, recipe, profile and bottleneck: [frame-thread-cpu.md](../../docs/rendering/frame-thread-cpu.md),
"HD Anulpha Pass on the Deck" (74.5 to 89.9 fps, total 10.2 to 7.8 ms).

## Open

- 3 of 54 one-second windows read 89.x: log a frame's phases when `total` passes 10 ms
  (`crates/game/src/app/session/phases.rs`, `end_frame`) and see what the slow ones share.
- `submit` levers: post-chain pass count (10 bloom downsample, 7 motion blur passes a frame), shared
  1x1 fallback textures (1,276 of 1,863 live textures), a third split point.
- `maintain` drops each frame's finished encoders for 0.8 ms (same page, "Indirect multi-draw on the
  Deck"): fewer or reused encoders is a lever. Race-pass `finish` cuts are not (split finish runs
  them on the worker).
- wgpu-core patches to propose upstream (init actions for initialised textures, sparse usage scopes,
  no re-merge of a bound group). No fork.
- Pulse's post-chain step (any one of SMAA, medium blur or `psp-3000` off removes about 1 ms of
  submit): look in `oag-post`.

## Next Steps

1. On the Deck under `flock -o ~/.cache/oag/deck.lock`, two interleaved runs per build:
   `--race --autopilot --no-audio --frame-log --seed 1 --no-intro --script 60:quit --track
   'Data\Environments\15_Anulpha_Pass\track.vex' --mode single_race`.
2. Profile with `perf record -g --call-graph fp -D 15000 -F 999` on a
   `-C force-frame-pointers=yes` build; `OAG_SPLIT_FINISH=0` for the single-encoder A/B.
3. Acceptance: no one-second window under 90 in 60 s; default circuit and Pulse no worse.
