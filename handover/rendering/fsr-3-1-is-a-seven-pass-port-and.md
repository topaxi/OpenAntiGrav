---
status: blocked-hardware
titles: [all]
updated: 2026-10-16
summary: "FSR 3.1 nobody has played; read FSR3 REN and OUT on the S24 and its intermediates formats from logcat"
---

# FSR 3.1 is ported, wired and selectable; nobody has played it

The route was decided by
[ADR-0012](../../docs/architecture/adr/0012-wgsl-upscalers-not-native-fidelityfx.md):
port the shaders to WGSL, drive no native SDK. Every renderer-side prerequisite
[modern-features.md](../../docs/overview/modern-features.md) listed - readable
depth, per-object motion vectors, sub-pixel jitter, a UI-free scene - landed
before this thread opened, so what is left is the port itself.

The permanent record of *what* is being ported and *how it deviates* is
[docs/rendering/fsr3.md](../../docs/rendering/fsr3.md). This file carries only
what is not done yet and the traps found on the way.

## Provenance, and why it is pinned

The reference is AMD's FidelityFX SDK at tag **`v1.1.4`**, commit
`c6efa6bf7f2027b3ec94f28578bb5965eabb9e55`. Nothing from it is vendored; it is
read from a scratch checkout outside the repository. The pin matters because
ADR-0012's whole mitigation for "a port is a fork" is that the WGSL stays
diffable against a named upstream, and `licences/AMD-FidelityFX-MIT.txt`
already sets the precedent by naming `v1.20210629` for FSR 1.

`v1.1.4` deliberately rather than SDK 2.x: 1.1.x is the last line that is MIT
source all the way down, with no FSR4 signed binaries anywhere in the tree.

To re-fetch it:

```sh
just fsr-reference   # into ~/.cache/oag-fsr/v1.1.4, never into the repo
```

## Traps found

- **`accumulation` and `luma_history` are render-sized, not
  presentation-sized**, despite their names, and getting that wrong produces no
  error at all - only the top-left corner of each is ever written, every read
  past it comes back zero, and the picture reads as "no history anywhere". Found
  by a readback test at pass 5, not by reading the descriptor table twice. The
  four that really are presentation-sized are `new_locks`,
  `internal_upscaled_color_1`/`_2` and the output.
- **Storable and filterable are different properties.** `R32Float` is
  baseline-storable and *not* baseline-filterable, so every intermediate some
  pass reads through the linear sampler needs `Rgba16Float` or `Rgba8Unorm`
  instead. Settle it by listing the `Sample*` callbacks the passes actually
  call - `SampleInputDepth` is declared and never called, which is the only
  reason the depth attachment's unfilterable binding is never a problem.
- **A dispatch cannot bind one texture as both a storage write and a sampled
  resource**, even when the shader ignores the read. The pyramid's level-0
  dispatch needed pointing at something other than the level it writes.
- **A dispatch is capped at 65535 workgroups per dimension**, which the
  buffer clear reached at 2880x1800 by being dispatched flat over the texel
  count. Everything walks a texture extent now. Note the shape of this and the
  MSAA one together: **both were found by playing, and both were invisible to a
  fixture small enough to be fast.** A test that runs the chain once at a real
  window size and a real anti-aliasing setting would have caught the pair.
- **MSAA changes the *type* of two inputs, and only playing it found that.**
  The scene's depth and velocity attachments are multisampled under
  `anti_aliasing = msaa4x`, which is a different WGSL binding type and a
  `create_bind_group` validation panic in the frame loop. Every test up to that
  point ran at sample count 1. `prepare_inputs` is now built twice and there is
  a test that runs both.
- **A small fixture catches size rules a realistic one never reaches.** 8x4
  render found the mip-count ceiling (a 4x2 target holds three levels, not six)
  and the resolution bug above.

- **`ffxFsr3UpscalerGetJitterOffset` is already what `oag_post::jitter`
  does.** `halton(index % phaseCount + 1, 2 or 3) - 0.5`, both axes, is
  upstream's function line for line - so `jitter::offset_pixels` turned out to
  be an accidental exact transliteration rather than a stand-in. Only the phase
  *count* was ours, and only that had to change.
- **The reconstructed-previous-depth pass scatters.** `ReconstructPrevDepth`
  writes up to four texels at reprojected positions with an `InterlockedMin`,
  so it cannot be a fragment pass and cannot avoid an atomic. See the doc page
  for why that became a storage *buffer* here rather than a storage texture.
- **Only two upstream passes use `groupshared` at all**, both of them the SPD
  pyramids. Everything else is per-pixel, which is what makes ADR-0012's
  predicted SPD substitution the *only* structural deviation rather than one of
  many.
- **Upstream ships no wave intrinsics in these headers.** `ffxWave*` appears
  nowhere under `gpu/fsr3upscaler/`, so there is no scalar-versus-wave fork to
  choose between - a worry that turned out not to exist.

## Open

### From the port itself

- **It has been captured once and never played**, and that capture now
  predates a behaviour change: a `--anti-aliasing fxaa` or `smaa` alongside
  `--upscaler fsr3` no longer runs the spatial pass at all, where before it ran
  it and discarded the result. The *picture* is the same either way - FSR 3.1
  never read that output - so the capture below still describes what FSR 3.1
  produces; what changed is that the frame no longer pays for a pass nothing
  reads. `just compare-upscalers`
  produces the three frames now and the FSR 3.1 one is a clean, artefact-free
  race frame that sits *between* bilinear and FSR 1 in apparent sharpness -
  cleaner edges than the blit, less crisp than FSR 1 and without FSR 1's
  ringing on the barrier slats. Whether that is right is a from-play judgement
  nobody has made. Three candidate explanations for the softness, in the order
  worth testing: the capture is nearly static (the craft is stationary for 240
  of its 300 ticks, which is the worst case for a temporal upscaler); RCAS runs
  at its default sharpness rather than the settings row's; and accumulation runs
  on gamma-encoded values, which biases a converging history bright in the
  shadows.
- **Accumulation runs in gamma, and upstream's runs in linear.** ADR-0020 makes
  gamma authoritative here and says nothing linearises, so there is no linear
  light to hand FSR 3.1 - see `docs/rendering/fsr3.md`. It is the *consistent*
  choice rather than the accurate one, and its visible cost is unmeasured. A
  ghost trail behind a dark object is where it would show.
- ~~**A camera cut does not reset the history.**~~ Fixed 2026-09-05:
  `scene::motion::CutWatch` observes `Race::camera_view()` and the player's
  own `RaceSim::respawns()` once a frame and reports a cut whenever either has
  moved since the last observation - a `SELECT`-cycled view change or the
  player's craft being put back after a `Reset` contact - and
  `record_frame` now reads `reset: phase == 0 || cut`. Pinned by four unit
  tests beside `CutWatch` in `motion.rs`, which need no adapter: this is a
  book-keeping question, not a pixel one, and the accumulation-clear a
  `reset` triggers is already covered by `reset_tests.rs`. **Deliberately
  the player's respawn count and not the field's** - the camera being
  watched is the player's, and an opponent recovering elsewhere on the
  circuit is not a cut in this shot, the same distinction
  `a_respawn_in_flight_makes_everything_visible` draws for the PVS.
  Documented in `docs/rendering/fsr3.md`.

  **What this does not settle, and could not from a unit test**: what a
  mid-race view switch or a respawn actually looks like through FSR 3.1 -
  whether the reset reads as a brief soft frame or a visible pop - is
  unread. That needs playing it, and belongs with the two open play items
  above rather than being guessed at here.

  **A discrepancy noticed in passing, not fixed**: `race/respawn.rs`'s own
  comment on the respawn path says "The camera is snapped ... and only for
  the player," but no snap call exists there - `Chase::snapped` is called
  from `Race::set_camera_view` and from `Race::start`, never from
  `Race::respawn`. The test `a_respawn_in_flight_makes_everything_visible`
  agrees with the code rather than the comment: "leaves the camera spring
  catching up." Whether the comment is stale or the snap is a real gap is a
  feel question for whoever owns respawn camera behaviour, not something
  this thread's scope covers.
- **`compute_motion_divergence` divides by zero on a perfectly static camera.**
  `saturate(reprojected_velocity / velocity_4k)` with both zero is `0/0`.
  Upstream has the same expression and relies on `saturate(NaN)` returning zero;
  a race always has motion so it never bites in play, but a still fixture walks
  straight into it. Noted rather than 'fixed', because changing it would be a
  divergence nobody has measured a need for.
- **Nothing is compared against upstream's own output.** There is no reference
  implementation to diff against without building the SDK, which ADR-0012
  declined.
- **The chain has now been timed on a Steam Deck, and the widening has
  not been.** Reported from play, 2026-09-04, dynamic resolution on: the dev
  overlay's `FSR3` row read **4-5 ms**, with `BLUR` in the same ballpark
  beside it. That closes the timer half of Next Step 2 and leaves the other
  half exactly where it was - the `info` line naming the intermediates' MiB
  is written once per allocation at `info` level and nobody has read it on
  the device, which is still the number
  [goals.md](../../docs/overview/goals.md)'s first tier is owed. The same
  question the dynamic-resolution thread left open about the ceiling
  allocation.

  **4-5 ms is coherent rather than anomalous, and this port's own two
  documented deviations are what predict it.** A shipped FSR2/3 lands in the
  low single-digit milliseconds on eight RDNA2 CUs at that panel; this one
  runs no FP16 path (`f32` throughout, where upstream leans on packed math
  that is double rate on that architecture) and widens every intermediate to
  the baseline-storable formats `resources.rs` picked - `R32Float` for a
  scalar upstream keeps at 16 bits, `Rgba16Float` for a two-channel pair - on
  a part whose memory is shared with the CPU. Roughly 1.5-2x a native chain
  is what those two together cost, and that is the gap.

  **The two levers, both taken 2026-10-16** (numbers and method in
  `docs/rendering/fsr3.md`, "What the two deviations cost, measured"): ~~narrow the
  storage formats~~ behind `Formats::probe` on the device (`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`
  now in `optional_features`), and ~~the FP16 path~~ behind `SHADER_F16` for `accumulate`'s history
  bicubic. On RDNA (Raphael iGPU, RX 7800 XT) the formats cut `FSR3 REN` 24 to 27 % and the memory
  32 %, the f16 history cuts `FSR3 OUT` 6 to 7 %; together 1.13x on the chain. **Not the 1.5 to
  2x the Deck reading predicted**: `OUT` is `accumulate`'s texture traffic, 2.3 ms of the iGPU's
  3.8 that no arithmetic change moves. **Found on the way: the bench measured reset frames**
  (every run reprojected nothing), so the split-screen cost table undercounts `accumulate` by
  about a third; the bench now resolves a steady-state frame.

  **Still owed: the phone.** The maintainer's S24 (Xclipse 940) read `FSR3 REN` 3 ms and `FSR3 OUT`
  7 ms before; the prediction from the RDNA numbers is roughly 2.2 and 6.5. The format probe also
  compiles a shader storing to the three formats, because an Android driver is where the
  `StorageImageExtendedFormats` SPIR-V capability (which wgpu declares without enabling the
  Vulkan feature) could differ; a phone that fails it falls back to the baseline and the `info`
  line says `baseline`. Nobody has looked at a moving race through the narrow or f16 path by eye.

- **The chain is timed in two halves, since 2026-09-04.**
  [ADR-0045](../../docs/architecture/adr/0045-fsr3-splits-into-a-scaled-and-a-presented-reading.md):
  `Fsr3::render` encodes two compute passes rather than one, split where the
  resolution changes, and `ChainTimestamps` carries a pair for each. The
  overlay's one `FSR3` row became two - `FSR3 REN` for the six dispatches at
  the render extent or half of it, `FSR3 OUT` for `accumulate` and `rcas` at
  presentation resolution. **Nobody has read them on the Deck yet**, and that
  reading is what picks the lever: a large `FSR3 OUT` points at the two
  presentation-resolution shaders (`accumulate.wgsl` is the port's biggest, at
  606 lines, and its history sample is 16 Lanczos taps a pixel), a large
  `FSR3 REN` points at the widened intermediates, which are mostly what the
  render-resolution passes read and write.

  Two pairs and not eight, deliberately: `TIMESTAMP_QUERY_INSIDE_PASSES` is
  not WebGPU-portable, so a per-dispatch breakdown means a compute pass per
  dispatch - eight claims a frame against a ring of four slots, and eight
  chances to reintroduce the unresolved-slot trap (`docs/rendering/fsr3.md`, "What it costs is measured"). **That trap was
  live for about twenty minutes while ADR-0045 was being written**, in the
  most ordinary way possible: a scripted edit inserted the new ring's
  `resolve` at the first `upscale_timer` match in `frame.rs`, which is the
  *claim* site, not the resolve site. The result compiled, the full `just`
  gate passed, and every frame after the fourth would have been silently
  unmeasured - a claimed slot that is never resolved never comes back. Nothing
  in the test suite reaches the frame loop's timer plumbing, which is why the
  gate was no evidence at all. Read `frame.rs`'s claim/abandon/resolve trio
  together before touching any of them.

  The split's own cost is unmeasured: the chain was one compute pass and is
  now two, so the sum of the two readings is not exactly what the single pair
  reported. A `--presented` capture is byte-identical either side of it, so
  the *picture* is untouched.
- **The fallback ladder's lowest rung cannot be exercised here.** Both adapters
  on this machine report `DownlevelFlags::COMPUTE_SHADERS`, so a green run is
  not evidence that a compute-less adapter degrades to FSR 1 rather than
  failing to boot. Same shape of hole as the missing-`TIMESTAMP_QUERY` case.

## Next Steps

0. **On the S24, read `FSR3 REN` and `FSR3 OUT` on the new APK** (`[graphics] perf_overlay = dev`,
   UPSCALER = FSR 3, render scale 50), and read the `info` line `FSR 3.1 intermediates (... formats)`
   from `adb logcat` to see which path the phone took.
1. **Read `FSR3 REN` against `FSR3 OUT` on the Deck.** That single comparison
   is what decides between the two levers above, and it is now one look at the
   overlay rather than a profiling project. Everything else in this list is
   older than that question.
2. **Play it, and read the two numbers while you do.**
   `just play --race --upscaler fsr3 --render-scale 50` with
   `[graphics] perf_overlay = dev`, and look at a *moving* frame: the capture is
   nearly static and is the wrong instrument for the one thing a temporal
   upscaler is for. Ghosting behind the craft and shimmer on the barrier slats
   are what to watch; `GPU SCENE x.xx MS  FSR3 x.xx MS` is what the chain costs,
   and the `info` line at the first race frame is what it holds. Both are wired
   and neither has been read.
3. ~~**Read the same two on a Steam Deck.**~~ Half done, 2026-09-04: the
   `FSR3` row reads **4-5 ms** there with dynamic resolution on - see Open
   above for what that number does and does not settle. **What is still
   unread is the `info` line**, which is the one the widening argument has
   been waiting on since the port opened: 93.8 MiB against upstream's 70.2 at
   1080p/50 % is the number to check against what the device actually has. It
   is logged at `info` on the first race frame of an allocation, so it wants a
   run with the log level up rather than another look at the overlay.
4. Decide whether `fsr3` should be a default anywhere. It is off by default and
   the row already offers it; `Scale::default` is `FULL`, so like `fsr1` it is
   inert until a player lowers the render scale - except that unlike `fsr1` it
   is *not* inert at 100 %, because a temporal resolve still has more samples
   than one frame carries.
