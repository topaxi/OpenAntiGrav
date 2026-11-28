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
last commit is 2020-04-10 (last push 2020-11-28; its one pull request, #1 of
2025-04-15, has no response). The fork `atrac3p-decoder2` 0.2.1
(`chyyran/atrac3p-decoder`) changes more than `rodio`: its five commits update
its dependencies, move to `bitstream`'s static Huffman tables, keep the tables in
generated form, remove the `rodio` and `riff-wave-reader` integration and
allocate the large arrays on the heap (2026-08-20 and 2026-09-13). It has sent
no change upstream. It type-checks for `wasm32-unknown-unknown`, `aarch64-linux-android` and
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
There is at least one more fault, in blocks that carry no tones.

Nothing in the output marks a wrong block, so a caller cannot detect the fault
and fall back to `ffmpeg`.

### Which decoder is right: the PS2 recordings referee

**`ffmpeg` is right and the port is wrong (confidence 95).** The crate is a port
of FFmpeg's, so the two cannot referee each other. The PS2 disc can: it holds
the same sixteen soundtrack tracks ([ps2-audio.md](ps2-audio.md)) and the same
32 pre-race voice lines ([ps2-voice.md](ps2-voice.md)) as PCM that no ATRAC3+
decoder produced.

Method, over all 48 pairs of Pulse PSP EU and Pulse PS2 EU: decode each PSP
stream with `ffmpeg` and with `atrac3p-decoder2` as published; bring the PS2 PCM
to 44,100 Hz (music: polyphase 147/160, `scipy.signal.resample_poly`; voice:
already 44,100, left channel); align by the cross-correlation peak and fit one
gain per stream (both fitted on `ffmpeg`'s output; a gain a few percent off
could not make gaps of this size). Music pairs by duration, voice by best correlation, each a
bijection. All sixteen music tracks align at the same lag, -2,162 samples, at
correlation 0.965 to 0.996; voice correlates 0.493 to 0.985, the PSP and PS2
voice edits differing. A block counts where at least one decoder's error energy
is under a quarter of the recording's, which favours neither. A decoder is
"closer" where its error energy is under the other's by more than 10%.

| Blocks the decoders dispute | Counted | `ffmpeg` closer | Port closer | Within 10% | `ffmpeg` SNR to PS2 | Port SNR to PS2 |
| --- | --- | --- | --- | --- | --- | --- |
| Music, any difference | 27,736 | 7,927 | 4 | 19,805 | 15.3 dB | 5.2 dB |
| Music, difference over 0.05 | 10,469 | 4,299 | 1 | 6,169 | 14.4 dB | 2.0 dB |
| Voice, any difference | 2,185 | 1,569 | 30 | 586 | 20.3 dB | -34.3 dB |
| Voice, difference over 0.05 | 428 | 405 | 11 | 12 | 19.8 dB | -40.4 dB |

On the blocks where the two decoders agree, the error to the PS2 recording is
16.1 dB below the signal (music) and 20.0 dB (voice). `ffmpeg` holds that level
on the disputed blocks; the port does not. "Within 10%" is where the two differ
by less than the lossy encode already differs from the recording.

The same comparison judges any later candidate decoder.

## libavcodec in process

Trialled 2026-11-28: FFmpeg's `libavcodec` can replace the child process for ATRAC3+. On x86-64
Linux it is bit-identical to `ffmpeg` on every stream the four PSP discs ship
(confidence 98); on Android, Windows and wasm it is within 1 LSB. It is
**trialled, not wired**: `crates/avcodec` (`oag-avcodec`) is behind the
`libavcodec` feature, off by default, and nothing in the game links it.

### Build route

- **Source**: the release tarball `ffmpeg-9.1.tar.xz`, SHA-256
  `1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433`; its
  detached signature verifies against the FFmpeg release key
  `FCF986EA15E6E293A5644F10B4322F04D67658D8`. Unmodified. `build.rs` takes it
  from `OAG_FFMPEG_TARBALL` or downloads it with `curl`, and checks the hash
  either way.
- **Configure**: `--disable-everything --disable-programs --disable-doc
  --disable-network --disable-autodetect --disable-avformat --disable-avfilter
  --disable-avdevice --disable-swscale --disable-swresample --disable-debug
  --enable-static --disable-shared --enable-pic --enable-decoder=atrac3p`.
  `--enable-gpl`, `--enable-nonfree` and `--enable-version3` are never passed,
  and configure reports "LGPL version 2.1 or later".
- **FFI**: a C shim (`crates/avcodec/shim/oag_av.c`) owns every FFmpeg struct,
  so there is no `bindgen` and no libclang. Rust declares a handful of
  functions over an opaque pointer. We feed packets from our own demuxers, so
  `libavformat` is not built.
- **Rejected: `ffmpeg-sys-next` 9.1.1** (and its fork family). Its `build`
  feature `git clone`s a branch with no hash, exposes no `--disable-everything`
  or per-decoder switch, panics on Android without `cargo-ndk`'s variables and
  needs `bindgen`. `quercus-ffmpeg-bootstrap` is GPL-3.0 and `ramp-ffmpeg-sys`
  states no licence.
- **Names**: configure calls the decoder `atrac3p`, `avcodec_find_decoder_by_name`
  calls it `atrac3plus`; Bink video is `bink`. Configure ignores an unknown
  `--enable-decoder` name without a word.

### PCM against the child process

The reference is the existing path, `oag_music::at3` (`ffmpeg -f s16le`). The
trial converts its floats as `libswresample` does (`oag_avcodec::to_s16`:
scale by 32,768, `lrintf`, saturate).
`crates/avcodec/tests/atrac3p_ground_truth.rs` walks every `.wad` entry,
`SND0.AT3` and `.PMF` audio track of each disc:

| Disc | `.at3` in `Data.wad` | in `FEData.wad` | `SND0.AT3` | Movies with audio (all in `Data.wad`) | Samples per channel | Differing |
| --- | --- | --- | --- | --- | --- | --- |
| Pulse PSP EU | 92 | 1 | 1 | 8 at 560, 2 at 744 | 195,694,592 | 0 |
| Pulse PSP USA | 92 | 1 | 1 | 8 at 560, 2 at 744 | 195,694,592 | 0 |
| Pure PSP EU | 23 | 2 | 1 | 10 at 560 | 213,741,568 | 0 |
| Pure PSP USA | 23 | 2 | 1 | 8 at 560 | 209,078,272 | 0 |

That is against both the system `ffmpeg` n9.1 and the pinned build players
download (BtbN n8.1.3-27, `linux64-lgpl`). `frontend1.at3` is 2,613,248
interleaved samples and `Intro.PMF`'s audio 3,543,040.

**Bit-identity on x86 needs the x86 assembly, so it needs NASM at build
time.** Built with `--disable-x86asm`, or with `av_force_cpu_flags(0)`, 1,656
samples of `frontend1.at3` and 2,024 of `Intro.PMF` differ, each by 1. Without
NASM `build.rs` warns and builds the C paths. The trial used NASM 3.02.

Other targets, each against the same Linux child's PCM (Pulse PSP EU, 104
streams, 364,765,184 samples):

| Target | Samples differing | Largest | Notes |
| --- | --- | --- | --- |
| Android arm64, Galaxy S21 | 228,471 (0.063%) | 1 | NEON; about 480 times real time on one core |
| `wasm32-wasip1` under wasmtime | 215,730 (0.059%) | 1 | no SIMD |
| Windows, MinGW, under Wine | 74 of 104 streams not identical | 1 (first 20 streams) | identical to the Windows child, below |

**On Windows the in-process decode is bit-identical to the Windows child** (the
pinned `win64-lgpl` `ffmpeg.exe`, the same Wine, all 104 streams), so Windows'
own child already differs from Linux's. The reference is per platform. This was
a MinGW build (what BtbN's binaries are), not MSVC (what `release.yml` builds).

The differences come from the build, not the decoder. On `Data.wad` entry 399,
an Android build with `-ffp-contract=off` and the C paths forced is
bit-identical to the x86-64 C paths: `clang` fuses multiply-adds on AArch64 by
default, and the NEON assembly is other code than x86's. Android has no child
process today, so there is no on-device reference; an `aarch64` desktop child
would use the same NEON, which was not measured. To repeat it elsewhere, run
the ground truth with `OAG_AVCODEC_DUMP=<dir>` (writes each stream's bare
blocks and the child's PCM) and decode them on the target with the
`decode_blocks` example.

### Web

Both ways work, with FFmpeg unmodified. Neither is in `build.rs` (it refuses
the target); they were run by hand.

- **Toolchain**: `clang` 23 and `wasm-ld`, plus the `wasi-libc` and
  `wasi-compiler-rt` packages (2 MiB). `wasm32-unknown-unknown` has no libc, so
  this is the one thing a web build would have to add. No Emscripten.
- **Configure**: the flags above with `--enable-cross-compile --target-os=none
  --arch=wasm32 --disable-asm --disable-pthreads` and `--cc="clang
  --target=wasm32-wasip1 --sysroot=<wasi-sysroot>"`. No source change, 70 s.
  Link with `-lwasi-emulated-process-clocks` (`libavutil` calls `clock`).
- **Separate module** the page calls: a WASI reactor of 541,707 bytes (231,368
  gzipped). A JavaScript host that stubs all 13 `wasi_snapshot_preview1`
  imports decodes the same PCM as wasmtime, under Node's V8.
- **Linked into `wasm32-unknown-unknown`** (the web build's target): a Rust
  `cdylib` linking the same two archives, the shim, `wasi-libc`'s `libc.a` and
  `libclang_rt.builtins.a` decodes the same PCM. It imports the same 13
  functions; a clean decode calls only `clock_time_get`. The error-log path
  calls `environ_sizes_get`, and `wasi-libc` exits the program if that stub
  fails.
- **Not tried**: `wasm-bindgen` packaging with those imports (they need a stub
  module the page supplies), `wasi-libc`'s allocator sharing memory with
  Rust's under load, `-msimd128`, and a real browser.

### Sizes

Static libraries (`atrac3p` only), and what linking adds to a stripped
release binary (`decode_blocks` with the feature against without it):

| Target | `libavcodec.a` | `libavutil.a` | Linked, added |
| --- | --- | --- | --- |
| x86-64 Linux | 843,212 | 1,501,882 | 1,243,912 |
| Android arm64 | 691,592 | 1,150,520 | 901,720 |

FFmpeg's configure and make take 19 s on 24 threads.

What each further decoder adds on top (bytes; `libavutil.a` does not move):

| Decoder | x86-64 `libavcodec.a` | x86-64 linked | arm64 `libavcodec.a` | arm64 linked |
| --- | --- | --- | --- | --- |
| `h264` | 1,924,818 | 1,593,904 | 1,630,334 | 1,329,592 |
| `mpeg2video` | 359,502 | 342,800 | 251,308 | 198,264 |
| `bink` (video) | 107,434 | 78,120 | 75,954 | 51,560 |
| `binkaudio_rdft` and `binkaudio_dct` | 11,308 | 5,656 | 10,062 | 5,216 |

The `stretch` feature adds `h264` and the Bink audio pair, and
`crates/avcodec/tests/stretch_ground_truth.rs` compares them on x86-64:
`Intro.PMF`'s first H.264 picture (480x272) and the whole first audio track of
HD's `studioliverpool.bik` (`binkaudio_dct`, 852,480 samples) are identical to
the child's. MPEG-2 and Bink video were sized, not decoded.

### Not measured

Windows with MSVC (what `release.yml` builds), macOS, iOS (not built: the
feature stays off there, as an optional per-target dependency allows), an
`aarch64` Linux desktop, and PCM against Sony's own decoder beyond what
[the PS2 referee](#which-decoder-is-right-the-ps2-recordings-referee) says of
FFmpeg.

## What is decided and what is open

- ATRAC3+ stays on `ffmpeg`, and a missing `ffmpeg` is a `warn` naming Pulse's
  and Pure's music (`oag_music::at3`).
- **Open, a maintainer decision**: wait for a fixed Rust port, allow a published
  patched fork (which "linked unmodified" does not cover), link FFmpeg's
  `libavcodec` or a standalone C++ decoder, or port carta5 under its ISC licence
  given its unstated provenance, after measuring it against FFmpeg.
- `libavcodec` in process is measured
  ([above](#libavcodec-in-process)).
  [ADR-0019](../architecture/adr/0019-atrac3plus-out-of-process.md) rejected it
  "for now": FFI in a workspace that denies `unsafe_code`, and a build-time
  dependency on every platform.
