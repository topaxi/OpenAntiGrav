---
status: measure
titles: [hd]
updated: 2026-12-03
summary: "HD race launch after the sprite memo and the row flip (24.6 G instructions): gtf decode, the pads thread's own reads, pipelines, race music"
categories: [tooling]
size: S (40)
difficulty: medium (40)
---

# HD race load: what is left after the ninth round

The ninth round (`docs/architecture/load-time.md`, "Ninth round") cut an HD Fury Vineta K
launch from 33.86 G to 27.55 G user instructions by decoding each circuit texture and each bank
waveform once. What the final build's profile still shows, inclusive, of 27.55 G (the sprite memo has since cut 6 %):

## Open

- **`gtf::decode::level`, 6 % inclusive** (`perf record`, HD Fury Vineta K, 25.5 G on
  `679f47fbc`) is the next sprite and texture decode cost. The sprite row flip is done
  (`docs/architecture/load-time.md`, "The row flip, cut").
- **The 1.7 G baseline gap.** The same launch read 27.26 G at the eleventh round's merge and
  25.54 G on `679f47fbc`; the cause is not measured. Build `40ce19e54` merged with the sprite
  memo beside main (Next Steps 1) and compare `perf report --no-children` symbol by symbol.
- **The pads thread, 9 %.** `race-pads` still inflates its own `.rcsmaterial` and model reads
  on its second handle (no read memo shared with the load's). Its textures now come from the
  shared picture memo.
- **Pipeline creation, 22 % (`process_overrides` 16 %).** The declined `wgpu-hal` stage cache;
  an HD census of pipelines created against pipelines bound (the eighth round's method) has not
  been taken.
- **Race music, 10 %** on its own thread: the MP3 decode of the track that plays. Needed.

## Next Steps

1. Measure: `perf stat -x, -e instructions:u oag-game data/images/hdfury-ps3-eu-dec.iso
   --no-audio --race --track /data/environments/01_vineta_k/track.vex --screenshot x.png
   --ticks 1` (frame-pointer release build, scratch `XDG_*`, five interleaved runs); rank with
   `perf record -e instructions:u -c 2000000 --user-callchains --call-graph fp`.
2. Duplicate reads: `RUST_LOG=warn,oag=debug,oag_assets=trace` and group the `memo miss`
   lines by lower-cased path with the leading `/` stripped.
3. A change here: check the 1-tick screenshot and a 900-tick `--dump-audio` WAV against main's.
   (The sprite memo landed in the eleventh round, `docs/architecture/load-time.md`: HD Fury 29.10 G
   to 27.26 G on this machine; the same code reads 5-6 % above the ninth round's figures, so
   compare only within a session.)
