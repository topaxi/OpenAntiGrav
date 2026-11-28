---
status: blocked-maintainer
titles: [pulse, pure, hd]
updated: 2026-11-28
summary: "ATRAC3+ (Pulse, Pure) and Bink audio (HD movies) still decode through ffmpeg; the Rust port decodes wrongly, so the next step is a maintainer decision"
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
  Neither crate's authors have been told (the fork has issues disabled).
- **Decision for the maintainer**, any of:
  - keep ATRAC3+ on `ffmpeg` and report the fault upstream;
  - allow a published, patched fork of the Rust port (needs every fault found
    first, and a new decision: "linked unmodified" does not cover it);
  - link FFmpeg's `libavcodec`, built with only the ATRAC3+ decoder (LGPL,
    unmodified). The same decoder as today's, so the strongest of these for
    correctness; ADR-0019 rejected it "for now" for the `unsafe` FFI and the
    build-time dependency. Android needs a cross-build; web is untried and
    probably a separate wasm module the page calls;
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

1. Get the maintainer's answer. If it is carta5, also get **explicit approval
   before executing its code**: the sandbox refused running the downloaded
   JavaScript once already. With that approval, decode Pulse's `frontend1.at3`
   with it (node, no dependencies: `decodeWavePcm` from `codec/index.js`)
   against `ffmpeg -f s16le` to see the tolerance before porting.
2. For carta5: port the decoder half into `oag-music` (`at3.rs` decode side, ahead of the
   `ffmpeg` resolver); prove it per file over every `Data.wad` RIFF ATRAC3+
   entry of both Pulse pressings and both Pure pressings, and every `.PMF`
   audio track, against FFmpeg; then `MovieAudioKind::Atrac3Plus` decodes in
   process too.
3. Bink audio only if wanted: read RAD's decoder in the HD EBOOT.
