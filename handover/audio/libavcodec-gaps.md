---
status: ready-to-wire
titles: [pulse, pure, hd]
updated: 2026-11-29
summary: "In-process codecs: retiring the child, the web publish job, iOS framework, the Deck speed, and first runs of the macOS and MSVC builds are left"
size: XL (50)
difficulty: medium (60)
---

# What `libavcodec` does not cover yet

ATRAC3+, Bink audio and every movie picture decode in process on every native
target - Linux, Android, iOS, macOS and Windows (MinGW and MSVC):
[ADR-0101](../../docs/architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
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
  is about nothing on Linux and Android, and only the decode-failure fallback
  everywhere else. `title_screen`'s PS2 launcher-card backdrop still shells
  `ffmpeg` for one IPU frame on every target (`crates/source`): `libavcodec`'s
  `ipu` decoder is linked, but its picture is YUV and `--disable-swscale` means
  the scale-to-card and YUV-to-RGBA are ours to write if that goes too.
- **iOS** (maintainer, 2026-11-28, ADR-0101 decision 3): linked statically like
  every other target while the app is not on the App Store, so the nightly `.ipa`
  may be published. A **dynamic framework**, as libVLC ships, is required before
  any App Store submission. Never built or run (no toolchain here); `build.rs`'s
  `ios` arm is untested.
- **macOS**: wired 2026-11-29 (`--target-os=darwin`, the `cc` flags carry the
  SDK). Cross-compiled from Linux with `zig cc` as `cc` for aarch64 and x86-64;
  never run - no Mac here, and the `macos` release job has not run either (it
  builds natively on `macos-latest`, where `make`/`clang`/`tar` ship with the
  system).
- **Windows with MSVC** (what `release.yml` ships): wired 2026-11-29. Native
  builds run FFmpeg's configure through `sh` (`OAG_SH` overrides) with `make`
  on `PATH` beside vcvars' `cl`/`lib`; the Linux `cargo-xwin` cross-build ran
  the game under Wine with movies decoding in process. The release job now
  provisions MSYS2 (`sh`, `make`), Chocolatey's NASM and vcvars64 scoped to
  the build step - written but never run; the first nightly or release shows
  whether it holds.
- **Web**: built (ADR-0107, `docs/tools/web.md`, "Codecs"): `oag_av.wasm`, loaded on
  first use. Left: `pages.yml` installs `clang lld llvm` from Ubuntu's archive for it,
  never run (Ubuntu 24.04's clang is 18 against wasi-sdk-34's LLVM 21 builtins; if
  that link fails, install wasi-sdk's own clang); 2048's `.mp4` H.264 is not fed to
  WebCodecs; pictures decode on the page's thread, not measured on a slow machine;
  Firefox and WebKit not run with it.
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
4. Watch the first Windows nightly/release: the MSVC build environment in
   `release.yml` is untried. Then run the macOS app on a real Mac.
