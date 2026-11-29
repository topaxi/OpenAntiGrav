---
status: ready-to-wire
titles: [pulse, pure, hd]
updated: 2026-11-29
summary: "In-process codecs: retiring the child, web, iOS framework, macOS and MSVC, the Deck speed are left"
size: XL (50)
difficulty: medium (60)
---

# What `libavcodec` does not cover yet

ATRAC3+, Bink audio and every movie picture decode in process on Linux, Android,
iOS and Windows (MinGW): [ADR-0101](../../docs/architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
[ADR-0105](../../docs/architecture/adr/0105-movies-decode-in-process-as-they-play.md),
`docs/formats/atrac3plus.md`, "libavcodec in process" and "Video decode speed",
and `docs/formats/bik.md`, "Audio packets".

## Open

- **Video leftovers**: real-time decode on the Steam Deck is not measured (the S21
  and om are). A container-hosted audio track (HD's Bink, 2048's AAC) is still
  decoded from a copy of the movie written under the movie directory
  (`movie::child::ensure_source`); feeding it from the blob would drop the last
  file a movie writes. MPEG-2's IDCT is not bit-exact by specification; the
  ground truth is FFmpeg against FFmpeg on x86-64.
- **Retire the child** for audio: `at3`'s and `container_audio`'s `ffmpeg` fallback
  go, `at3::decode_with_ffmpeg` stays for the ground truth or goes with it. After
  that the download offer's text (`OAG_FFMPEG_ASK`, "MUSIC AND MOVIES NEED FFMPEG")
  is about nothing on Linux and Android, and about movies and music on MSVC and
  macOS (where `movie::child` pipes pictures from the executable).
- **iOS** (maintainer, 2026-11-28, ADR-0101 decision 3): linked statically like
  every other target while the app is not on the App Store, so the nightly `.ipa`
  may be published. A **dynamic framework**, as libVLC ships, is required before
  any App Store submission. Never built or run (no toolchain here); `build.rs`'s
  `ios` arm is untested.
- **macOS**: not built for. Its `ffmpeg` fallback stays, and macOS has no pinned
  download.
- **Windows with MSVC** (what `release.yml` ships): keeps the child. A Linux
  cross-build with `cargo-xwin` works and matches MinGW's PCM
  (`atrac3plus.md`, "Windows with MSVC"). Covering the shipped zip means moving the
  job to a Linux cross-build or giving the Windows runner a shell, `make` and
  MSVC; the maintainer or lead picks.
- **Web**: the one platform left without it, pending a later lane. Linking into
  `wasm32-unknown-unknown` with `wasi-libc` and a separate module both worked in
  the trial (`atrac3plus.md`, "Web"); `wasm-bindgen` packaging was not tried.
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

## Next Steps

1. Measure `decode_movie` on the Deck (HD's 1080p reel and 2048's intro).
2. Retire the audio child once a release has shipped with the in-process path.
3. iOS framework packaging, on a machine with Xcode.
4. Decide the MSVC and macOS routes.
