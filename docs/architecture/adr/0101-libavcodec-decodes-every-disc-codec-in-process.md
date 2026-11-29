# ADR-0101: libavcodec decodes every disc codec in process on desktop and Android

## Status

Accepted (maintainer, 2026-11-28; iOS added the same day; decision 3 changed the same day, before publication, at the maintainer's choice: static on iOS until an App Store submission; decision 2 extended to macOS and Windows MSVC 2026-11-29). Supersedes
[ADR-0019](0019-atrac3plus-out-of-process.md) and the `ffmpeg` category of
[ADR-0024](0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md) for the codecs it
covers. ADR-0024's rules for Rust libraries and for our own decoders stand, and so does
ADR-0019's movie clock rule (a movie with sound is paced by its audio).

Built: ATRAC3+ and Bink audio; video (decision 8) by
[ADR-0105](0105-movies-decode-in-process-as-they-play.md), which supersedes
[ADR-0008](0008-av1-movie-cache.md) and [ADR-0017](0017-gstreamer-native-video.md).

## Context

ADR-0019 ran `ffmpeg` as a child process for ATRAC3+ and rejected linking `libavcodec`
"for now": FFI in a workspace that denies `unsafe_code`, and a build-time dependency on
every platform. Two things made that dearer than it looked. A player without `ffmpeg` has
no Pulse or Pure music, and Android has no `ffmpeg` to install at all. The Rust ATRAC3+
decoder found later gives wrong PCM
([atrac3plus.md](../../formats/atrac3plus.md), "The Rust port, measured 2026-11-28").

A trial the same day built FFmpeg from its release tarball and called it in process
(`atrac3plus.md`, "libavcodec in process"): on x86-64 Linux every one of the 278 ATRAC3+
streams of the four PSP discs came out bit-identical to the child process, Windows (MinGW)
bit-identical to the Windows child, Android within 1 LSB. HD's Bink audio came out
identical too ([bik.md](../../formats/bik.md), "Audio packets").

## Decision

1. **FFmpeg's `libavcodec` and `libavutil` are linked, unmodified, LGPL 2.1.** Built from
   the pinned release tarball (SHA-256 in `crates/avcodec/build.rs`, its signature checked
   when the pin was taken), configured with `--disable-everything` and only the decoders
   the game calls (`atrac3p`, `binkaudio_dct`, `binkaudio_rdft`). `--enable-gpl`,
   `--enable-nonfree` and `--enable-version3` are never passed. One aarch64 assembly file
   carries a GPL header: `--disable-arm-crc --disable-pmull` leave it empty, and the build
   fails on any other such file (`atrac3plus.md`, "A GPL header in an LGPL build"). A C shim owns every FFmpeg
   struct; the one crate with `unsafe` is `oag-avcodec`.
2. **It is on by default on every native target** - Linux, Android, iOS, macOS
   and Windows (MinGW and MSVC) - as a target-gated dependency of `oag-music` and
   `oag-game`, not as a Cargo feature a packaging build could drop with
   `--no-default-features`. The web is left out by decision, for a later change.
   macOS and Windows MSVC joined on 2026-11-29: macOS takes the iOS arm's
   configure route (`--target-os=darwin`, the `cc` flags carry the SDK), and MSVC
   runs FFmpeg's configure through `sh` (`OAG_SH` overrides) with `make` on
   `PATH` - MSYS2 has both - while a cross-build keeps the `clang-cl`/`lld-link`
   route. The Windows release job provisions exactly that on its runner; the MSVC
   code has run only as the Linux cross-build under Wine, and the macOS build
   only as a `zig cc` cross-compile - neither has run on its own target.
3. **On iOS it links statically, like every other target, while the app is not on the App
   Store.** The relinking route is the same as everywhere else (decision 7's obligations:
   this program's public source and `Cargo.lock`), so the nightly `.ipa` may be published.
   **Before any App Store submission it must ship as a dynamic framework**, the way libVLC
   does, because the store's terms add restrictions the LGPL forbids on the copy it
   distributes. Not verified: no iOS toolchain here, nothing was built or run.
4. **The `ffmpeg` child stays as the fallback** (a build without `libavcodec`, or a decode
   that fails), until a later change removes it.
5. **`symphonia`, `opus-rs` and `atrac9dec` stay.** They are pure Rust, they are web's
   audio, and `libavcodec` is built without their codecs.
6. **A decoder failure is an `Err`, never a panic across the FFI.** The C side has no
   callback into Rust; every FFmpeg error is a return code the shim passes through and Rust
   turns into an error, which the caller answers by trying the child. Its log is off.
7. **LGPL obligations** of the static link: the LICENCES screen carries the LGPL 2.1 text,
   FFmpeg's copyright, the exact source URL and hash, the notices of the compiled files
   with their own terms, and the Independent JPEG Group's credit
   (`licences/FFmpeg-NOTICE.txt`). A player relinks by building this program's public
   source with `OAG_FFMPEG_SOURCE_DIR` pointing at a changed FFmpeg tree, which skips the
   hash check.

8. **In-process video replaces the AV1 cache and GStreamer. Lands in a later change.**
   `libavcodec` will decode H.264 (`.PMF`), MPEG-2 (`.PSS`) and Bink pictures, so the
   transcode into lossless AV1 ([ADR-0008](0008-av1-movie-cache.md)) and the GStreamer
   path ([ADR-0017](0017-gstreamer-native-video.md)) go. Real-time decode on the Deck and
   the S21 has to be measured first, and the decoders cost size (`atrac3plus.md`,
   "Sizes"). Nothing of it is built.

## Consequences

- **In-process crash isolation is gone.** A fault inside FFmpeg on bad input takes the
  game with it, where the child process only failed its decode. The input is the player's
  own disc and DLC.
- **Building needs a C toolchain, `make`, `tar` with xz, and `curl`** (or
  `OAG_FFMPEG_TARBALL`), and NASM on x86-64. Without NASM the build warns and the PCM is
  1 LSB off the executable's; without the others it fails. `OAG_FFMPEG_CACHE_DIR` keeps the
  build across target directories, which CI uses. Every build of the workspace on these
  targets pays it once per profile, about 20 s on 24 threads.
- **PCM equals the platform's own `ffmpeg` where one was measured** (x86-64 Linux with
  NASM, Windows MinGW) and is within 1 LSB of the Linux child elsewhere.
- **Patents were not checked.** The maintainer's view (2026-11-28) is that a library
  thousands of projects ship is not a blocker, and to react if a problem appears.
- A future codec is one `--enable-decoder` and one function in `oag-avcodec`, at the cost
  measured in `atrac3plus.md`, "Sizes". Nothing is added until something calls it.
