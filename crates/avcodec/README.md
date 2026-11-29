# oag-avcodec

FFmpeg's `libavcodec`, built from an unmodified, hash-pinned release tarball
(LGPL configuration, only the decoders asked for) and linked in process:
ATRAC3+, Bink audio and every movie's pictures (ADR-0101, ADR-0105;
`docs/formats/atrac3plus.md`, "libavcodec in process"). `oag-music` and
`oag-game` link it on every native target - Linux, Android, iOS, macOS and
Windows (MinGW and MSVC); only the web build leaves it out.

The code is behind the `libavcodec` feature; without it the crate is empty and
needs no C toolchain. It is a leaf: it depends on no workspace crate (its tests
do), and it is the one place with `unsafe` for an FFI. A small C shim
(`shim/oag_av.c`) owns every FFmpeg struct, and Rust sees only opaque pointers
and plain buffers.
