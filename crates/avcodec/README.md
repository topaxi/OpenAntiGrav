# oag-avcodec

A **trial**, off by default: FFmpeg's `libavcodec`, built from an unmodified,
hash-pinned release tarball (LGPL configuration, only the decoders asked for)
and linked in process. Nothing in the game uses it yet; the numbers are in
`docs/formats/atrac3plus.md`.

Enable with `--features libavcodec`; without it the crate is empty and needs no
C toolchain. It is the one crate here with `unsafe` for an FFI: a small C shim
(`shim/oag_av.c`) owns every FFmpeg struct, and Rust sees only opaque pointers
and plain buffers. It depends on no workspace crate.
