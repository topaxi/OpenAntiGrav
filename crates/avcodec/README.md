# oag-avcodec

FFmpeg's `libavcodec`, built from an unmodified, hash-pinned release tarball
(LGPL configuration, only the decoders asked for) and linked in process:
ATRAC3+ and Bink audio (ADR-0101; `docs/formats/atrac3plus.md`, "libavcodec in
process"). `oag-music` links it on Linux, Android, iOS and Windows (MinGW).

The code is behind the `libavcodec` feature; without it the crate is empty and
needs no C toolchain. It is a leaf: it depends on no workspace crate (its tests
do), and it is the one place with `unsafe` for an FFI. A small C shim
(`shim/oag_av.c`) owns every FFmpeg struct, and Rust sees only opaque pointers
and plain buffers.
