---
status: measure
titles: [hd, pulse]
updated: 2026-12-04
summary: "S21 HD perf plan: ribbons upload 52-byte vertices (scene -0.24 ms); next psys is_running, indexed HD tube; wgpu 31 unpin"
categories: [rendering, tooling]
size: L (40)
difficulty: medium (40)
---

# The S21's HD frame: ranked proposals, and what to measure first

A read-only review of the 2026-11-25 S21 profile (`docs/tools/android.md`, "What the frame thread
waits for" and "Where an HD frame goes on the S21"; leads in
[hd-on-the-s21-is-gpu-bound-and-the-advert-cards-cost-3-ms.md](hd-on-the-s21-is-gpu-bound-and-the-advert-cards-cost-3-ms.md)).
No code changed. Baseline: Galaxy S21 (Mali-G78), HD Vineta K forward, render scale 25 (476x270),
REFLECTION RESOLUTION `auto` at quarter: 26.3 ms from a cool start, 34.8 ms warm.

## What the review found (re-derived from that lane's own captures)

1. **The frame is not bound by GPU compute.** Across that lane's five baseline runs, the frame
   follows the CPU cap at a constant GPU clock (858 MHz: 26.3 ms with the A78s at 2080 MHz, 29.9 ms at
   1456 MHz) and barely follows the GPU clock (A78s at 1456 MHz: 29.9 ms at 858 MHz, 34.8 ms at
   403 MHz; the scene row 9.3 to 10.7 ms). About 4 to 5 ms of the frame scales with the GPU clock.
   Single runs with different start temperatures: confidence 50.
2. **Mali's backend thread sits in series with the GPU.** In the same Perfetto capture
   (`sched_slice` of `mali-cmar-backe` between matched presents) it is on the CPU 10.7 ms a frame in
   35 slices, on the A78 cores, and 4.2 ms of that falls in the gap after the previous frame's fence
   (gap 3.7 to 7.1 ms, p10 to p90). In the 60 s `simpleperf` record 41 % of its CPU time is the
   job-submit `ioctl` (`cmarp_submit_atoms_to_base`), 14 % reading completions. 35 slices a frame is
   about one per render pass: the frame has about 34. So a render pass costs about 0.3 ms of serial
   driver time here, whatever it shades.
3. **"The advert cards cost pixels" was shown on a Radeon 610M, not on the Mali.** On the S21 the
   eight card passes (1.05 M pixels) read 1.3 to 1.6 ms and HD's bloom chain (14 to 16 passes, about
   0.2 M pixels) reads 2.8 to 3.2 ms: the same 0.16 to 0.23 ms a pass. Single-pass rows read lower
   (0.05 to 0.12 ms), so this is confidence 50, not a law.
4. **The originals redraw every card every frame** (Pulse: GE dump, confidence 92,
   `docs/ghidra/functions/psp-pulse-usa/billboards.md`; HD: `Billboard_UpdateAndRender`, confidence
   82, `docs/ghidra/functions/ps3-hdfury-eu/billboards.md`). "Draw a still card once" is already
   measured and dropped (`docs/rendering/frame-thread-cpu.md`, "Why `submit` is the bottleneck").
5. **The pass rows under-report on this GPU**: every skip toggle reads 2 to 6 times its row.
   Anything keyed on a row (REFLECTION RESOLUTION `auto`'s 10 % rule) is biased low on a tiler.
6. **`submit` 8.1 ms** is `finish` 5.3 ms plus `Queue::submit` 2.8 ms. Of the thread's CPU time:
   Mali's own entry points about 25 %, wgpu validation proper 8 to 10 %, `write_buffer` and its
   staging buffers 6 %. The driver's `memset` is per-draw command memory, not descriptor or uniform
   churn. None of it is the limit for HD today; it is for Pulse on this phone.
7. **The track's shading costs 30 to 50 times the cards' per pixel on Mali** (65 to 90 ns a pixel
   from the glass target's size steps and the render-scale steps; 4.4 times on an RX 7800 XT), and it
   does not follow the GPU clock. HD's DXT textures are decoded to RGBA8 here. Nobody has looked
   inside the scene pass on this GPU.

## Open

- ASTC is the default on a device without BC (`docs/rendering/texture-compression.md`), so its
  known limits now reach a first-time player: Wipeout Zone's two-stage mismatch while the cache
  fills, the cache with no size cap, and Omega's BC7 encode time (unmeasured on a phone).
- The wgpu trunk pin (`docs/architecture/dependency-upgrades.md`, "Git pins"; `docs/tools/android.md`, "wgpu trunk
  (the git pin) against 30.0.2"), each measured by the S21 protocol there:
  - Go back to crates.io when wgpu 31 ships (`wgpu` and `naga` = "31", drop the rev, re-run the six-frame picture
    check and one S21 round).
  - Trunk has two speeds on the S21 (about 18 ms, then 27 ms). The slow mode is #10319's; what gives the fast one is
    unknown (a perfetto fence trace per mode).
  - The `hd_zoom` pass timestamp reads 1.6 to 2.9 ms on trunk against 0.1 to 0.2 ms on 30.0.2; probably the hoisted
    barrier inside the timestamp pair, unproven.
  - Host GPU p50 at 1080p read about 5 % higher on trunk, inside 30.0.2's spread in one round; re-measure idle.
Ranked. Gains are S21 frame ms on the baseline; "RDNA" is the RX 7800 XT at 1080p, where the whole
scene is 1.5 ms. Every "fidelity none" item passes the byte-identity or pair checks before it merges.

**Do now**

2. **Fewer small passes.** A render pass costs 0.14 to 0.41 ms on the S21, about 0.015 to 0.03 ms
   on the Deck (`docs/tools/android.md`, "What a render pass costs").
   - **The bloom ladder fold is parked** on branch `bloom-ladder-fold-parked` (maintainer: the
     ladder is the original's own 256x256 R16F halving chain): it saves about 1.1 ms on the S21
     (two in-run toggles; 2.2 ms on a third) and moves 1-2/255 on up to 7.7 % of pixels in 12 of
     16 HD pairs. A version replaying the halvings with half-precision rounding in one pass was
     not byte-identical either.
   - **Velocity-less cards and glass: not worth it.** With the cards culled, leaving every card
     out reads 28.9 against 28.3 ms on the S21 (noise), which bounds what their velocity
     attachment can cost; the glass target at quarter is about 14 k pixels.

5. ~~Measure the track's shading on Mali~~ **measured, one fix landed** (`s21-shading`): the rich
   tenth of the circuit's draws costs half the scene pass (`track-rich` 11.1 to 5.6 ms of scene
   GPU, 4.3 ms of frame); the plain nine tenths read 0.8 ms of pass but 3.5 ms of frame, and
   texture bandwidth (`mips`) 0.8 and 1.6 ms. One run each; the frame reading is the safer one.
   `circuit_lighting = simplified` (plain surfaces only) is unmeasured on the S21, bounded by about
   3.5 ms of frame. `malioc`: the
   rich shader spilled 512 bytes of stack at 64 registers and 50 % occupancy. Folding the row kinds
   a circuit's table lacks (`program_codes`, `rate_codes`) took it to 304 bytes: S21 scene GPU -2.4
   to -3.0 ms and fence period -3.2 to -3.7 ms in-run, frame -0.6 to -1.6 ms; Deck -8 % (1080p) and
   -10 % (4K); byte-identical on 26 shots across HD, Omega, 2048 and Pulse, Zone included
   (`docs/rendering/hires-gpu-levers.md`, "A circuit's row kinds fold where its table has none").
   **Still open**: 304 bytes of stack remain (208 with every kind folded); the rest of the spill is
   the uber-shader's live state. A `malioc` bisect over `lit_colour`'s blocks (the scratch method:
   stub a function, re-run `malioc --core Mali-G78`) is the next read; 4 h; confidence 30.

**Later**

6. One upload per frame instead of a staging buffer per `write_buffer`: HD frame 0 (its thread -0.5
   ms), Pulse on the S21 -0.5 to -0.9 ms; 6 h; same plumbing as item 4.
7. Submit and present on their own thread: Pulse on the S21 -3 to -5 ms if its 6.5 ms present block
   is the driver's submit; HD 0; 14 h; confidence 40.
8. The cards' size as a setting (`original` default, `auto` on the reflection controller): only if
   their pixels turn out to matter on Mali; setting-gated; 4 h.
9. Race pass: store velocity and depth only when a pass reads them: -0.5 to -1.0 ms at render scale
   100 on the S21, nothing at 25; 5 h.

Not proposed, each already measured: dropping the depth prepass on a tiler (it pays), skipping the
glass target when no glass shows, a third swapchain image, a portrait or pre-rotated surface.

- **What is left of HD's chain under BLOOM `off`** (`docs/rendering/bloom-setting.md`): 1.9 ms of
  `post_chain_ms`, the luminance ladder, the adaptation and the encode. The parked fold
  (`bloom-ladder-fold-parked`, about 1.1 ms) moves 1-2/255 and was parked for fidelity; whether
  it may apply under `reduced` and `off`, where the picture is already not the original's, is the
  maintainer's call. Measure with the doc's "Reproducing" command, `--bloom off`, against the
  branch's APK.
- **What BLOOM buys under the phone's own dynamic resolution is not sized**
  (`docs/rendering/bloom-setting.md`, "With dynamic resolution running": one run of each value, the
  saving read as pixels). Run the doc's "Reproducing" command without `--render-scale`, so the
  profile's target (60 fps, floor 25) governs, `original`, `off`, `off`, `original`, cooling
  between, and compare the median `render=` size as well as `frame_ms`.

### From the 2026-12-04 frame-thread profile

Same phone and command as [frame-thread-cpu.md](../../docs/rendering/frame-thread-cpu.md), "The
ribbon's vertex on the S21", APK of main `ff9bca6b8`. Times are from one 20 s record from about racing
second 25 (`simpleperf record --app org.openantigrav.game -e cpu-clock -f 1500 -g --trace-offcpu
--duration 20`, then `binary_cache_builder.py -lib <dir with the unstripped liboag_android.so>` and
`scripts/android-simpleperf-phases.py perf.data binary_cache android_main`). `android_main` was on the
CPU 59 % of the record: `finish` 20.1 % of wall time, draw-list building 15.2 %, `Queue::submit`
8.5 %, `Race::tick` 8.2 %, present wait 42.7 %.

The frame is **26 render passes and one compute pass** with one advert card shown, not the "about 34"
of finding 2: advert card, behind-the-glass, probe blend (compute), race, two downsamples, eight ladder
levels, zoom history, adapt, gate, two blurs, encode, FXAA, blit to the presentation target, two HUD
layers, composite to the surface, the dev perf overlay. The Mali backend thread reads 3.5 to 4.0 ms of
CPU a frame by `/proc` ticks.

Ranked, none started:

1. **`oag_fx::psys::System::is_running`: 443 ms self of the 20 s**, the largest single item (about
   3.7 % of the thread's CPU). It scans every particle of every pool; callers
   `RaceView::capture_poses` 47 %, `psys::Stage::advance` 30 %, `RaceView::advance_stage` 22 %. Tick
   side, so outside the 2026-12-04 lane's change kinds. Next: keep a live-particle count in `System`
   (or test the emitters first and remember the last live index), prove the same answer with a test
   that runs an effect to its end, re-record and compare the symbol's self time. 2 to 3 h.
2. **Index HD's trail tube**: 2 vertices a ring instead of 6 a segment (330 against 972 a craft), over
   what the 52-byte vertex already saved. `exhaust.wesl` reads no `vertex_index`. Pad a strip to the
   between-ticks ring count with a repeated pair (zero-area quads) so one static index buffer serves
   every frame; the PSP ribbon stays a list. `Tube::extend_vertices` read 220 ms of the 20 s before
   this lane. Pixel check: the `cmp` set of "The ribbon's vertex". 3 h.
3. **Particle vertices are 104 bytes too**: 255 to 377 KB a frame uploaded from
   `psys/pipeline.rs` (desktop census), and `psys::System::extend_layer` is 290 ms self. The pipeline
   reads `position`, `colour`, `texcoord`, `lightmap_texcoord` and `sun_mask`, not a prefix, so it
   needs its own vertex type and offsets. 4 h; gain unmeasured.
4. **Take the after-build `simpleperf`** to attribute the ribbon saving (same command, APK of
   `a1846e0d8` or later), and two more cooled runs a side if the whole-thread figure matters. 30 min.
5. **Bind-array tracking in wgpu**: `register_init_action` 337 ms and `TextureUsageScope::merge_single`
   297 ms self, per texture of each array group set (about 50 sets and 1,150 elements a desktop
   frame). wgpu trunk already drops a redundant `set_bind_group`, so only fewer distinct groups a pass
   would cut it. Not sized.

Measured and not worth it:

- **Merging the tail passes** (blit with the two HUD layers, composite with the dev overlay; -2 to -3
  passes, exact): leaving the whole HUD out (`OAG_SKIP_PASSES=hud`, 10 s toggles, nine windows) reads
  -0.53 +- 0.48 ms of `android_main` and -0.33 +- 0.24 ms of the Mali thread, so one or two passes
  cannot be read, and the merge needs the HUD's renderers to record into the blit's pass.
- **Skipping unchanged `write_buffer`s**: about a quarter of the writes repeat their last bytes (11 %
  of the bytes) in a live desktop race; the gain is under what this phone resolves.

## Next Steps

3. Log one timestamp pair from the first pass's begin to the last pass's end as its own frame-log
   field, so the rows' sum has a denominator.
4. Repeat the cool and warm baselines three times each and regress the frame on the GPU and A78
   clocks `scripts/android-perf-poll.sh` already logs, to firm up finding 1.
5. When a finding above is confirmed by a run, write it into `docs/tools/android.md` with its
   command; this thread is the only place findings 1, 2, 3 and 7 are written down today.
