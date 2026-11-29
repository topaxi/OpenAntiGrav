# ADR-0107: The web decodes disc codecs through a separate libavcodec module

## Status

Proposed (2026-11-29). Extends [ADR-0101](0101-libavcodec-decodes-every-disc-codec-in-process.md)
(decision 2 left the web out "for a later change") and
[ADR-0105](0105-movies-decode-in-process-as-they-play.md) to the browser.

## Context

In a browser Pulse's and Pure's ATRAC3+ music was absent, `.PMF` movies played silent,
and the PS2's MPEG-2 and IPU movies and HD's Bink movies had no picture
([web.md](../../tools/web.md), "Sound" and "Movies"). A browser has no `ffmpeg` to run,
and WebCodecs decodes only AV1, H.264, HEVC, VP8 and VP9. The ADR-0101 trial built
FFmpeg for wasm32 with `clang` and `wasi-libc` two ways: linked into the game's module,
and as a module of its own ([atrac3plus.md](../../formats/atrac3plus.md), "Web").

Measured 2026-11-29 ([web.md](../../tools/web.md), "Codecs"):

- On Pulse PSP EU's `frontend1.at3`, Chromium 158 and Node decode the same PCM. It is
  within 1 LSB of the desktop's: 1,658 of 2,613,248 samples differ from the NASM build,
  and 38 from the C paths.
- With the six decoders below the module is 764,428 bytes (313,539 gzipped). With H.264
  as well it would be 1,784,206 bytes.

## Decision

1. **FFmpeg is a WebAssembly module of its own, `oag_av.wasm`, not part of the game's
   module.**
   - It is the same pinned tarball, unmodified, and the same C shim
     (`crates/avcodec/shim/oag_av.c`), linked as a WASI reactor against `wasi-libc` and
     compiler-rt. The whole toolchain, `clang` included, is the pinned wasi-sdk-34 release,
     so local and CI builds use the same compiler; no Emscripten.
   - `scripts/build-web-avcodec.sh` builds it, and `scripts/build-web.sh` puts it under
     `pkg/<hash>/` with the glue it pairs with.
   - Keeping it apart leaves the game's module free of a C library, and lets a player
     relink FFmpeg by replacing one file (decision 5).
2. **It carries only what the browser lacks:** `atrac3p`, `binkaudio_dct`,
   `binkaudio_rdft`, `mpeg2video`, `ipu` and `bink`.
   - H.264 stays on WebCodecs (`web/movie.js`).
   - `scripts/check-web-avcodec.mjs` opens every one of them by name when the module is
     built, and the build fails if one does not open.
3. **`oag-avcodec`'s API is the same on the web.**
   - The `web` feature (wasm32) puts the FFI behind `web/avcodec.js`. Each shim function
     becomes a synchronous call that copies bytes into the decoder module's memory and
     copies its output back.
   - `oag_music::inprocess` and `oag_game::movie::libav` run unchanged. `cfg(oag_libavcodec)`
     is set on the web as everywhere else.
   - A browser keeps no decode cache:
     - ATRAC3+ decodes into memory.
     - A Bink track decodes from the container's bytes.
     - Pictures decode on the page's thread, through the inline `Feed`.
4. **The module loads on first use, once per realm.**
   - The first decoder opened on the page's thread, or on a Web Worker, fetches and
     compiles the module synchronously and keeps it. The callers are synchronous, and a
     handle never leaves its realm.
   - A title that never asks for one of these codecs never fetches it. Omega was checked in
     a browser. 2048's `.mp4` is H.264, so it is refused before the module is asked.
   - If the module does not load, it is not retried. The music stays absent and is reported
     once (`oag_music::at3::NoDecoderHere`), as before.
5. **The LGPL is met the same way as natively, plus a relinking route of the web's own.**
   - The LICENCES screen lists FFmpeg on the web, with wasi-libc and compiler-rt notices.
   - A player relinks by running `scripts/build-web-avcodec.sh` with
     `OAG_FFMPEG_SOURCE_DIR` and replacing `pkg/<hash>/oag_av.wasm`
     (`licences/FFmpeg-NOTICE.txt`).

## Consequences

- Pulse's and Pure's music and `.PMF` sound, the PS2's movies, and HD's movies and their
  sound play in a browser.
- The landing page grows by `avcodec.js` (7,861 bytes). A title that needs a codec
  fetches 764,428 bytes more, uncompressed, once. HTTP caching serves the copy each
  worker realm loads.
- Building the page downloads the wasi-sdk release (192 MB once, 236 MB unpacked of it)
  and FFmpeg's tarball, and needs `node`. The
  `web-compile` check does not need them; publishing the page does.
- Pictures decode on the page's thread. HD's 1080p Bink reel showed no frame gap over
  40 ms in headless Chromium on the development machine. A slower machine may drop frames
  there, where the WebCodecs path decodes on the browser's own threads.
- The module has no SIMD and no threads (`--disable-asm --disable-pthreads`).
