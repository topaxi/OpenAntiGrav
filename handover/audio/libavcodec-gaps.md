---
status: measure
titles: [pulse, pure, hd, 2048]
updated: 2026-11-30
summary: "macOS and Windows never run for real; the web publish job never run, iOS framework and the Deck's decode speed are open"
size: L (40)
difficulty: medium (50)
---

# What `libavcodec` does not cover yet

Every native build decodes ATRAC3+, Bink audio, every movie picture and the PS2
launcher card in process, and the game runs no `ffmpeg`:
[ADR-0101](../../docs/architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
[ADR-0105](../../docs/architecture/adr/0105-movies-decode-in-process-as-they-play.md),
[ADR-0106](../../docs/architecture/adr/0106-no-build-needs-the-ffmpeg-executable.md),
`docs/formats/atrac3plus.md`, "libavcodec in process" and "Video decode speed",
`docs/formats/bik.md`, "Audio packets".

## Open

- **Never run on their own targets**: macOS (only `zig cc` cross-compiles of
  `oag-avcodec`, not the game), a native Windows build with MSYS2, the cross-built
  exe on real Windows (Wine only), and `release.yml`'s Windows and macOS jobs on
  GitHub (the Windows commands ran in an `ubuntu:24.04` container).
- **FFmpeg cache key leftovers** (`docs/formats/atrac3plus.md`, "libavcodec in
  process"): NASM's version is not in it, and a target directory that has built
  once does not rerun `build.rs` when the compiler is upgraded in place. The CI
  key steps (`ci.yml`, `release.yml`) have only had `act -l`.
- **Video leftovers**: real-time decode on the Steam Deck is not measured (the S21
  and om are). MPEG-2's IDCT is not bit-exact by specification; the ground truth
  is FFmpeg against FFmpeg on x86-64.
- **iOS** (maintainer, 2026-11-28, ADR-0101 decision 3): linked statically like
  every other target while the app is not on the App Store, so the nightly `.ipa`
  may be published. A **dynamic framework**, as libVLC ships, is required before
  any App Store submission. Never built or run (no toolchain here); `build.rs`'s
  `ios` arm is untested.
- **Web**: built (ADR-0107, `docs/tools/web.md`, "Codecs"): `oag_av.wasm`, loaded on
  first use, built with the pinned wasi-sdk's own clang. 2048's `.mp4` plays
  through WebCodecs (`docs/tools/web.md`, "2048's `.mp4`"). Left: `pages.yml` has
  not run it (only `act` syntax checks); pictures decode on the page's thread, not
  measured on a slow machine; Firefox and WebKit run neither the module nor
  2048's `.mp4`.
- **NASM on gate hosts**: om has it; nobby needs it, else the ground truth holds
  1 LSB only there. `build.rs` does not rerun when `nasm` appears on `PATH`: a host
  that built without it keeps the C paths until `cargo clean -p oag-avcodec`.
- **FFmpeg's GPL header on `libavutil/aarch64/crc.S`** (maintainer's call to file
  upstream): "libavutil/aarch64/crc.S in 9.1 carries a GPL v2+ header, unlike the
  rest of libavutil; it is built into LGPL configurations on aarch64. Is it meant
  to be LGPL?" We disable what it holds (`atrac3plus.md`).
- **Report the Rust port's fault upstream** (maintainer's call):
  "`waves_synth` in `src/decoder.rs` computes `start_pos << 2 - reg_offset as
  i32`, which is `start_pos << (2 - reg_offset)`: it panics in debug and gives
  wrong PCM in release; it should be `(start_pos << 2) - reg_offset`. At least
  one more fault gives wrong PCM in blocks without tones."
- **Web Bink audio** now goes through `oag_video::packets::bink_audio` and
  `inprocess::bink_packets`; `check-web` compiles it, no browser has run it.
- **A large `.mp4` doubles while it opens**: `bb2048.mp4` (153.6 MiB) peaks at
  about 309 MiB because `oag_video::packets` gathers the picture packets while the
  caller still holds the whole file (`docs/formats/bik.md`, "What a movie holds
  for its sound"). A lead for its own lane.
- **Orphaned copies on disk**: nothing reads or removes the old movie directory
  (`data/cache/movies`, `~/.cache/oag/movies`), old Bink `.s16le` cache entries,
  or the ground truths' `data/cache/hd-movie-ground-truth` and
  `data/cache/movie-container-audio-ground-truth`.

## Next Steps

1. Watch the first nightly's Windows and macOS jobs, and run both artifacts.
2. Measure `decode_movie` on the Deck (HD's 1080p reel and 2048's intro).
3. iOS framework packaging, on a machine with Xcode.
