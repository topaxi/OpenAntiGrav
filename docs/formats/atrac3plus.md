# ATRAC3+ (ATRAC3plus)

Sony's ATRAC3+ is the music, front-end loops, voice clips and movie sound of
Wipeout Pulse and Pure on the PSP: RIFF-wrapped `.at3` entries in `Data.wad`
(`WAVE_FORMAT_EXTENSIBLE`, 44,100 Hz, 2,048 samples a block, 560 bytes a block
stereo and 280 mono), and the audio stream of every `.PMF` movie (560 or 744
bytes a block, [pmf.md](pmf.md#audio-framing)). Pulse PS2 does not use it: its
music and voice are PCM ([ps2-audio.md](ps2-audio.md)).

It is the one game-audio codec still decoded out of process, by `ffmpeg`
([ADR-0019](../architecture/adr/0019-atrac3plus-out-of-process.md),
`oag_music::at3`). Without `ffmpeg` (Android, the browser, a desktop without
it) Pulse and Pure play no music. This page is the census of what could
replace it.

## Census of decoders, 2026-11-19, revised 2026-11-28

The licence bar for a dependency is
[ADR-0024](../architecture/adr/0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md)'s,
"The license bar": prefer permissive; "a weak or file-level copyleft (MPL,
LGPL) is acceptable where it is linked unmodified and the alternative is
materially worse". So an LGPL decoder may be **linked**, unmodified. Porting or
copying its code into our `MIT OR Apache-2.0` crates is still ruled out.

| Implementation | Language | Licence | ATRAC3+ | Derived from | Usable |
| --- | --- | --- | --- | --- | --- |
| FFmpeg `atrac3plus*.c` | C | LGPL-2.1+ | full decoder | its own reverse engineering | run as a program, as today |
| PPSSPP `at3_standalone` | C++ | LGPL-2.1+ | full decoder | FFmpeg | not evaluated: needs a C++ toolchain and FFI on every target |
| [`atrac3p-decoder`](https://github.com/tarkah/atrac3p-decoder) 0.1.2 | Rust | LGPL-2.1+ | decoder, `.at3` only | FFmpeg | **no**: cannot be linked here, and decodes wrongly ([below](#the-rust-port-measured-2026-11-28)) |
| [`atrac3p-decoder2`](https://github.com/chyyran/atrac3p-decoder) 0.2.1, a fork of the above | Rust | LGPL-2.1+ | decoder, `.at3` only | the above | **no**: decodes wrongly, same PCM |
| [`codec-atrac`](https://github.com/pschatzmann/codec-atrac) | C++ | LGPL-2.1+ | decoder | FFmpeg | not evaluated, as PPSSPP's |
| [atracdenc](https://github.com/dcherednik/atracdenc) | C++ | LGPL-2.1 | encoder | its own | no: an encoder |
| [atrac3_decoder](https://github.com/bobrost/atrac3_decoder) | C | MIT | **ATRAC3 only** (MiniDisc LP2) | its own | no: a different codec |
| [atrac-encoder](https://github.com/kai-h/atrac-encoder) | C99, Python | MIT | **ATRAC3 only** (LP2/LP4) | its own | no: a different codec |
| [ATRACTool](https://github.com/XyLe-GBP/ATRACTool) | C# | MIT | converter | Sony's own command-line tools, run as programs | no: not a decoder |
| [**carta5**](https://github.com/aynik/carta5) 0.6.0 | JavaScript | **ISC** | encoder and decoder; mono, stereo, 5.1, 7.1; 41 profiles incl. 44.1 kHz stereo 96 kbps (560 bytes) and mono 48 kbps (280 bytes) | **not stated** | **the one candidate** |

Sony publishes no ATRAC3+ bitstream specification. The
[MultimediaWiki page](https://wiki.multimedia.cx/index.php/ATRAC3plus)
describes the decoder's stages (16-band PQF, MDCT, gain compensation, tone
synthesis, power compensation) but none of the variable-length codebooks,
quantiser tables or the PQF prototype filter, and a decoder cannot be written
without them. Outside the LGPL code those exist only in Sony's firmware and
tools.

### carta5

ISC, 37,611 lines of JavaScript under `codec/`, no runtime dependencies, one
author, first published 2026-08-19 with the whole codec in its first commit.
Its README and history state no provenance, and nothing in it names FFmpeg or
atracdenc. Two structural signs point away from FFmpeg: its tables are stored
as float32 bit patterns (`float32FromBits`), and its QMF synthesis is laid out
as delay rows and modulation coefficients rather than FFmpeg's DCT-IV form.
Both are consistent with tables read out of a Sony binary, which is how
LibAtrac9 came to be, but this is **inferred, not shown** (confidence 40).

**Not measured.** Running its decoder on a Pulse track to compare it with
FFmpeg was not done in this lane: executing the downloaded code was refused by
the sandbox. A port to Rust would be roughly 5,000 lines (the decoder half of
`codec/syntax`, `codec/dequantization`, `codec/synthesis`, `codec/signal` and
the tables it reads).

## The Rust port, measured 2026-11-28

The maintainer asked for `atrac3p-decoder` linked unmodified. It was measured
and not wired.

**0.1.2 does not link.** It depends on `rodio` 0.11, so `cpal` 0.11 and
`alsa-sys` 0.1. Beside the workspace's `cpal` 0.18 (`alsa-sys` 0.4) cargo
refuses to build: "multiple packages link to native library `alsa`". Upstream's
last commit is 2020-04-10. The fork `atrac3p-decoder2` 0.2.1 removes `rodio`,
and type-checks for `wasm32-unknown-unknown`, `aarch64-linux-android` and
`x86_64-pc-windows-gnu`.

**Both give byte-identical PCM, and it is not `ffmpeg`'s.** Five streams of
Pulse PSP EU, four RIFF entries of `Data.wad` (indices as `oag-wad list` numbers
them) and one movie, decoded by the crate and by `ffmpeg` n9.1
(`-f f32le -acodec pcm_f32le`). Sample counts match on all five and no frame
error is logged. A block is "off" when any sample differs by more than 2e-5 of
full scale; the `i16` column converts the crate's float as
`round(x * 32768)`, clamped.

| Stream | Blocks off | Max difference | RMS | SNR | `i16` max | `i16` samples differing |
| --- | --- | --- | --- | --- | --- | --- |
| Entry 500, stereo 560 | 2004 of 4402 | 0.498 | 8.2e-3 | 28.1 dB | 16302 | 34.8% |
| Entry 399, stereo 560 with `smpl` | 28 of 161 | 0.398 | 7.7e-3 | 32.4 dB | 13034 | 11.4% |
| Entry 886, mono 560 | 53 of 290 | 0.729 | 1.65e-2 | 21.6 dB | 23889 | 12.2% |
| Entry 909, mono 280 | 0 of 51 | 1.8e-7 | 1.3e-8 | 134.5 dB | 1 | 0.019% |
| `Intro.PMF`, stereo 744 | 347 of 865 | 0.145 | 8.7e-3 | 27.1 dB | 4755 | 31.4% |

The mono 280 row says the transform and filter bank agree, and that sample
alignment and scaling are right. The movie's frames were wrapped in the RIFF
header `oag_music::at3::riff` writes, so the crate's `.at3`-only API would cover
movie audio too.

**One fault is located (confidence 95).** `waves_synth` in `src/decoder.rs`
(line 535 of 0.2.1; the line is in 0.1.2 too) computes a tone's start as
`envelope.start_pos << 2 - reg_offset as i32`. Rust binds `-` tighter than
`<<`, so with `reg_offset` 128 the shift count is -126: a debug build panics with
"attempt to shift left with overflow" (on entry 886), and a release build masks
the count and never subtracts the 128. Parenthesised as `(start_pos << 2) -
reg_offset` in a throwaway copy, entry 886 goes from 53 blocks off to 32, none
newly off, so on those 21 blocks the corrected crate and `ffmpeg` agree.

**The rest is not located.** The other four rows do not move with that fix.
There is at least one more fault, in blocks that carry no tones. Which decoder
is right on those blocks is **not shown**: the crate is a port of FFmpeg's, so a
difference points at the port first, but nothing here proves it. FFmpeg's
descendants cannot referee; only Sony's decoder, or carta5 if its independence
held, could.

Nothing in the output marks a wrong block, so a caller cannot detect the fault
and fall back to `ffmpeg`.

## What is decided and what is open

- ATRAC3+ stays on `ffmpeg`, and a missing `ffmpeg` is a `warn` naming Pulse's
  and Pure's music (`oag_music::at3`).
- **Open, a maintainer decision**: wait for a fixed Rust port, allow a published
  patched fork (which "linked unmodified" does not cover), link FFmpeg's
  `libavcodec` or a standalone C++ decoder, or port carta5 under its ISC licence
  given its unstated provenance, after measuring it against FFmpeg.
- `libavcodec` in process is the decoder `ffmpeg` already runs, so its PCM is
  expected to be today's (not built or measured).
  [ADR-0019](../architecture/adr/0019-atrac3plus-out-of-process.md) rejected it
  "for now": FFI in a workspace that denies `unsafe_code`, and a build-time
  dependency on every platform. The browser build is untried.
