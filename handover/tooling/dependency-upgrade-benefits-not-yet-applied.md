---
status: parked
titles: [all]
updated: 2026-12-16
summary: "Dependency benefits left: winit 0.31, web-transport-quinn/rind, cpal 0.19, Vulkan over DXGI on Windows, zip zstd-rs, HDR, mixer bench"
categories: [rendering, audio]
size: L (40)
difficulty: medium (40)
---

# Dependency upgrade benefits not yet applied

The upgrade lane ([`docs/architecture/dependency-upgrades.md`](../../docs/architecture/dependency-upgrades.md))
took every dependency to its newest release or named why not, read the
changelog of each, and applied what was small: PS3 sector decryption as one
batch (aes 0.9), the HRTF block at 513 frames (hrtf 0.10). What follows is what
was too big or is waiting on an upstream release. Impact is what a player or a
build would gain; size and confidence follow `HANDOVER.md`'s scale. None of
the numbers below is measured unless it says so.

## Open

- **wgpu 30's surface colour space** (`SurfaceConfiguration::color_space`,
  `SurfaceColorSpace::{ExtendedSrgbLinear, Bt2100Pq, DisplayP3, ...}`,
  `Surface::display_hdr_info()` for luminance and headroom). `oag-game`'s
  surface setup (`crates/game/src/app/gpu.rs`) takes `Auto`, which is the old
  behaviour. A real HDR or wide-gamut output would follow the HDR target and
  tone-map work that is already a thread
  (`handover/rendering/hdr-target-and-tone-map-per-title.md`). Impact: HDR
  displays only (none of the maintainer's test displays is known to be HDR),
  moderate. Size L (40), difficulty medium (50). Vulkan's extended colour
  spaces depend on the driver, so a RADV and a Deck check come first.
- **Headphone mixer cost, rerun.** hrtf 0.10 changed the convolver (one
  crossfaded block, per-ear tails merged) and `binaural::BLOCK` is now 513
  frames. One voice costs 1.29 ms of CPU per second of audio at 513, against
  3.35 ms at 512 and 3.04 ms at 256 (measured, release-shaped test build on the
  workstation, not through the mixer). The 128-voice and Deck figures in
  `docs/ghidra/functions/psp-pulse-usa/positional-audio.md` (the mixer table and
  "Cost on a Steam Deck") predate it. Re-run the same bench on the Deck and put the
  new table beside the old. Impact: confirms (or refutes) a headphones-mode CPU
  saving of about 2x on weak CPUs; the Deck and S24 are the machines it matters
  on. Size S (70), difficulty easy (80), needs the Deck (`blocked-hardware` when
  it is offered).
- **hrtf 0.10's per-block gain** (`HrtfContext::new_gain` / `prev_gain`,
  interpolated across the block with the direction) is passed as 1.0 in
  `binaural.rs`; the mixer applies voice gain afterwards. Moving distance gain
  into it would remove any step at block edges when a placed voice moves
  quickly. Impact: small and unmeasured (an audible zipper has not been
  reported). Size XS (60), difficulty easy (70). Only worth doing if a listening
  check hears a step.
- **winit 0.31** is at `0.31.0-beta.5` (2026-12-08; split into `winit-x11`, `winit-wayland`
  and the like). Moving to it may drop the second copies 0.30 forces: `x11rb`
  0.13 (ours is held there for it) and `tiny-skia` 0.11 through
  `sctk-adwaita`; the beta's own dependency lists were not read. Impact: a
  smaller and faster build and one `x11rb`; no player-visible change expected.
  Size XL (30), difficulty hard (40): the event-loop and window API changed.
  Wait for the stable release; reopen as an `oag-game` and `oag-view` migration
  lane then. It also turns the startup panic on an X server without RandR into an
  error (`docs/rendering/dynamic-resolution.md`); it does not make one work.
- **web-transport-quinn 0.14 follow-ups** (the bump itself landed with `rind`
  as the provider; `docs/architecture/dependency-upgrades.md`, ranked row 6).
  Unadopted: `with_system_roots` for a CA-signed public server,
  `with_congestion_control(LowLatency)` (BBR) and `with_transport_config` for
  the link, response headers on `reject`, and the `qlog` feature. Measuring
  command for the congestion choice: the `oag-net` loopback tests with a
  lossy path. Size S (60), difficulty easy (60).
- **`rind` 0.5 with the next web-transport-quinn.** 0.14.0 takes `rind` 0.3, so
  `rind-rustls` stays at 0.23.3 (0.23.5 would build a second `rind`). Upstream's default
  branch is on 0.5 ([#611](https://github.com/moq-dev/web-transport/pull/611)). When a
  release carries it, move `web-transport-quinn` and `rind-rustls` together. Check:
  `cargo tree -i rind` shows one version. Size XS (70), difficulty easy (80).
- **zip's `zstd-rs` feature** (zip 9.8.0,
  [#1329](https://github.com/zip-rs/zip2/pull/1329)) would let the web build read zstd mod
  entries and drop the C `zstd-sys` build, which `crates/mod/Cargo.toml` names as the
  reason zstd is native-only. **Blocked**: it builds `libzstd-rs-sys`
  0.0.1-prerelease.2, a pre-release reading a stranger's file. `oag-mod` compiles with it
  on native. When a stable release exists:
  `cargo check -p oag-mod --target wasm32-unknown-unknown` with the feature on.
  Size S (60), difficulty easy (60).
- **Vulkan over a DXGI swapchain on Windows** (wgpu 31,
  `VulkanBackendOptions::swapchain_kind`, off by default): the compositor path a
  D3D12 window gets, under our Vulkan renderer. Impact: frame pacing and latency in a
  window on Windows, unmeasured. Needs a Windows machine
  (`blocked-hardware`). Size S (50), difficulty easy (50).
- **cpal 0.19 xruns** (`CallbackInfo::xrun()`, unreleased) replace the timed
  late-callback count in `crates/audio/src/output.rs`; 0.18.2 reports
  PipeWire, CoreAudio and AAudio xruns as `ErrorKind::Xrun` but 0.19 removes
  that kind again, so wait for 0.19. Size S (60), difficulty easy (60).

## Next Steps

1. When the maintainer next has a Deck on the desk, run the headphone mixer
   bench (S) and close that item.
2. Open the web-transport-quinn 0.14 follow-ups when a lossy-path measurement is
   wanted, and the winit 0.31 lane when it is stable. wasmtime 52 takes `wat` 1.264 with it. The `x11rb` 0.13 copy goes with winit and
   `arboard` (`docs/architecture/dependency-upgrades.md`, "Held back on 2026-12-16" and
   "Benefits ranked").
3. Decide the HDR direction with the existing HDR target thread before anything
   in `gpu.rs` changes.
