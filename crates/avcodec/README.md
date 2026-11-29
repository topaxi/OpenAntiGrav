# oag-avcodec

FFmpeg's `libavcodec`, built from an unmodified, hash-pinned release tarball
(LGPL configuration, only the decoders asked for) and linked in process:
ATRAC3+, Bink audio and every movie's pictures (ADR-0101, ADR-0105;
`docs/formats/atrac3plus.md`, "libavcodec in process"). `oag-music` and
`oag-game` link it on every native target - Linux, Android, iOS, macOS and
Windows (MinGW and MSVC). In a browser the `web` feature gives the same API over
`oag_av.wasm`, the same FFmpeg and shim built as a module of their own that the
page loads on first use (ADR-0107, `scripts/build-web-avcodec.sh`).

The code is behind those two features; without either the crate is empty and
needs no C toolchain. It is a leaf: it depends on no workspace crate (its tests
do), and it is the one place with `unsafe` for an FFI (`src/native.rs`). A small C shim
(`shim/oag_av.c`) owns every FFmpeg struct, and Rust sees only opaque pointers
and plain buffers.
