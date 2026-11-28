---
status: ready-to-wire
titles: [pulse, pure, hd]
updated: 2026-11-28
summary: "In-process ATRAC3+/Bink: video, retiring the child, web, iOS framework, macOS and MSVC are left"
size: XL (50)
difficulty: medium (60)
---

# What `libavcodec` does not cover yet

ATRAC3+ and Bink audio decode in process on Linux, Android, iOS and Windows
(MinGW): [ADR-0101](../../docs/architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
`docs/formats/atrac3plus.md`, "libavcodec in process", and
`docs/formats/bik.md`, "Audio packets".

## Open

- **Video** (the movie lane): `.PMF` H.264, `.PSS` MPEG-2 and Bink pictures still
  go through the `ffmpeg` child into the AV1 cache. Without `ffmpeg` the intro is
  skipped, so HD's logo audio, decoded in process, is not heard either. ADR-0101
  announces that ADR-0008 and ADR-0017 are superseded when this lands. Real-time
  decode on the Deck and the S21 is not measured; MPEG-2's IDCT is not
  bit-exact by specification.
- **Retire the child** for audio: `at3`'s and `container_audio`'s `ffmpeg` fallback
  go, `at3::decode_with_ffmpeg` stays for the ground truth or goes with it. After
  that the download offer's text (`OAG_FFMPEG_ASK`, "MUSIC AND MOVIES NEED FFMPEG")
  is only about movies, which it already overstates on Linux and Android.
- **iOS** (maintainer, 2026-11-28): a **dynamic framework**, as libVLC ships, so
  the library can be replaced. Not packaged: the build links statically and has
  never been built or run (no toolchain here). `build.rs`'s `ios` arm is
  untested. The `.ipa` must not be distributed until the framework exists; the
  release's `ios` job publishes nothing today.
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

1. Video: decode a whole `.PMF`, `.PSS` and `.bik` movie in real time on the Deck
   and the S21 from `oag-video`'s demuxers, then replace the transcode.
2. Retire the audio child once a release has shipped with the in-process path.
3. iOS framework packaging, on a machine with Xcode.
4. Decide the MSVC and macOS routes.
