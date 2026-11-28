---
status: blocked-maintainer
titles: [pulse, pure, hd]
updated: 2026-11-28
summary: "ATRAC3+ and Bink audio still need ffmpeg; libavcodec in process was trialled and works; adopting it needs an ADR and a yes"
difficulty: hard (70)
---

# ATRAC3+ and Bink audio still need `ffmpeg`

2026-11-19, lane `inprocess-audio`. Every other codec decodes in process now:
ATRAC9 (2048 and Omega, `docs/formats/atrac9.md`), MP3 (HD), Wwise media
(Omega), AAC (2048's `intro.mp4`, `docs/formats/mp4.md`), PCM (Pulse PS2).
GitHub #26 (no music in Pulse without `ffmpeg`) and Android are what is left.

## Open

- **ATRAC3+**: the census is `docs/formats/atrac3plus.md`.
- **The Rust port was measured and rejected (2026-11-28, lane
  `atrac3p-inprocess`)**: `atrac3p-decoder` 0.1.2 cannot link beside our `cpal`;
  its fork `atrac3p-decoder2` 0.2.1 links but gives wrong PCM. One fault is
  located (a shift precedence bug in `waves_synth`), at least one more is not.
  Numbers: `docs/formats/atrac3plus.md`, "The Rust port, measured 2026-11-28".
  The PS2 disc's PCM of the same recordings sides with `ffmpeg` (same page,
  "Which decoder is right"); use that comparison on any later candidate.
  Neither crate's authors have been told (the fork has issues disabled), and
  filing it is the maintainer's call. The report to send: "`waves_synth` in
  `src/decoder.rs` computes `start_pos << 2 - reg_offset as i32`, which is
  `start_pos << (2 - reg_offset)`: it panics in debug and gives wrong PCM in
  release; it should be `(start_pos << 2) - reg_offset`. At least one more
  fault gives wrong PCM in blocks without tones."
- **`libavcodec` in process was trialled (2026-11-28, lane `libavcodec-trial`)**
  and works: `crates/avcodec`, feature off by default, nothing links it. Results,
  sizes and build route: `docs/formats/atrac3plus.md`, "libavcodec in process".
  In short: unmodified FFmpeg 9.1 from a hash-pinned tarball, LGPL 2.1
  configuration; x86-64 Linux bit-identical to the `ffmpeg` child on all 278
  ATRAC3+ streams of the four PSP discs (needs NASM, else 1 LSB off); Android
  and wasm within 1 LSB of that; Windows MinGW identical to the Windows
  `ffmpeg.exe`, which itself differs from Linux's;
  web works both as a separate module and linked into `wasm32-unknown-unknown`
  with `wasi-libc`; +1.2 MB x86-64, +0.9 MB Android.
- **The maintainer's points (2026-11-28)**:
  - the case is stronger for video than for ATRAC3+: one dependency would cover
    H.264 (`.PMF`), MPEG-2 (`.PSS`), Bink video and audio, and ATRAC3+;
  - patents are not a blocker: it is a third-party library thousands of projects
    ship, react if a problem appears;
  - it might also replace codecs already linked or vendored. Those are
    `symphonia` (MP3, FLAC, Vorbis, Ogg, AAC, MP4), `opus-rs`, `atrac9dec`
    (vendored, patched) and `re_rav1d` (the AV1 cache). Not measured: what
    that costs where those work today, since they are pure Rust and reach web
    and iOS, and the iOS build would leave an LGPL `libavcodec` out.
  Adopting it would supersede or revise ADR-0008, 0017, 0019 and 0024.
- **Decision for the maintainer**, any of:
  - keep ATRAC3+ on `ffmpeg` and report the fault upstream;
  - allow a published, patched fork of the Rust port (needs every fault found
    first, and a new decision: "linked unmodified" does not cover it);
  - link FFmpeg's `libavcodec`, built with only the ATRAC3+ decoder (LGPL,
    unmodified). The same decoder as today's, so the strongest of these for
    correctness; ADR-0019 rejected it "for now" for the `unsafe` FFI and the
    build-time dependency. Trialled on every target we could run (above);
  - link PPSSPP's standalone C++ decoder or `codec-atrac` unmodified (LGPL;
    C++ toolchain and FFI on every target, web included; not evaluated);
  - port carta5's decoder half to Rust under ISC (keep its notice, roughly
    5,000 lines). Its decoder was never run: executing the downloaded code was
    refused by the sandbox. A port is our own decoder for a codec we did not
    invent, the category
    [ADR-0024](../../docs/architecture/adr/0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md)
    forbids, so a yes needs a superseding ADR.
- **Bink audio**: no permissive decoder; the MultimediaWiki page leaves the
  coefficient packing and the RLE table's use out (`docs/formats/bik.md`, "Why
  Bink audio is still decoded by `ffmpeg`"). RAD's decoder is in HD's EBOOT.

## Next Steps

1. **Get the maintainer's yes or no on an ADR** (supersedes ADR-0019; ADR-0024's
   "linked unmodified" LGPL rule covers it). Proposed content:
   - adopt `libavcodec` for **ATRAC3+ only**, in process, on desktop and
     Android, built by `oag-avcodec` as trialled; iOS leaves the feature out;
     the `ffmpeg` child stays the fallback while the feature is off;
   - web as a second step: link into `wasm32-unknown-unknown` with `wasi-libc`
     (the build gains `clang`, `wasm-ld`, `wasi-libc`, `wasi-compiler-rt`) or
     ship a separate module; pick after a `wasm-bindgen` packaging attempt;
   - say what a build needs: a C compiler, `make`, `tar`, NASM on x86 for
     bit-identity, and the tarball (download in `build.rs`, or vendor it; decide
     which, CI caching and distro packaging care);
   - settle the LGPL obligations of a **static** link before shipping (relinking
     and source offer, the notice on the LICENCES screen through
     `scripts/gen-licences.py`); not checked by this trial;
   - accept that PCM equals the platform's own child where one was measured
     (x86-64 Linux with NASM, Windows MinGW) and is within 1 LSB of the Linux
     child elsewhere.
2. **Video stays out of that ADR.** `libavcodec` could replace the video
   `ffmpeg` child too (`h264` +1.6 MB, `mpeg2video` +0.34 MB, `bink` +78 KB,
   x86-64), but today's path transcodes to an AV1 cache that `re_rav1d` plays
   (ADR-0008, with `libaom` in the child). Replacing it means decoding live or
   keeping `ffmpeg` for the encode, a separate trial: decode a whole `.PMF`,
   `.PSS` and `.bik` movie in real time on the Deck and the S21, from
   `oag-video`'s demuxers. MPEG-2's IDCT is not bit-exact by specification and
   was not decoded here.
3. Before wiring: build it for Windows with MSVC (what `release.yml` uses;
   only MinGW was tried, and `build.rs` refuses MSVC) and macOS.
   An `aarch64` Linux desktop child is unmeasured too (the pinned one needs
   glibc, so it does not run on the phone); comparing it would say whether
   Android's 1 LSB is the platform's own, as on Windows.
4. Do not replace `symphonia`, `atrac9dec`, `opus-rs` or `re_rav1d`: they are
   pure Rust and reach web and iOS, and `libavcodec` would add nothing there.
5. Wiring, once decided: `oag_music::at3` decodes through `oag-avcodec` ahead of
   the `ffmpeg` resolver, and `MovieAudioKind::Atrac3Plus` decodes in process.
6. Bink audio is covered by the same library if adopted (identical on HD's logo
   reel); without it, read RAD's decoder in the HD EBOOT.
