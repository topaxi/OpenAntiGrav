# PSP prototype

A prototype that answers questions before any backend interface is designed (ADR-0123,
section 3). Its own Cargo workspace: nothing in the main build, gate or release reaches it,
and it is not meant to be merged as it is.

`hello/` prints a line of text. `build.sh` makes `EBOOT.PBP` for `mipsel-sony-psp`.

`cargo-psp` is not on the pinned nightly as released: build it from `rust-psp` revision
`0aeb0b54` (the last before it requires nightly 2026-12-10), outside this repository, and put
it on `PATH`. The `psp` library comes from crates.io: a git dependency would clone all of
`rust-lang/rust` through a submodule.

Copy `EBOOT.PBP` to `ms0:/PSP/GAME/OAG/` on a memory stick of a PSP that runs homebrew, and
start it from the Game menu.
