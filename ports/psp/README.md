# PSP prototype

A prototype that answers questions before any backend interface is designed (ADR-0123,
section 3). Its own Cargo workspace: nothing in the main build, gate or release reaches it,
and it is not meant to be merged as it is.

`hello/` prints a line of text. `circuit/` draws the circuit of a pack with the GE: the pack is
made by the 3DS prototype's packer with `--psp`, and the reader, its camera and its path are the
3DS's. `build.sh` makes `EBOOT.PBP` files for `mipsel-sony-psp`.

```sh
cargo run --release -p n3ds-packer -- <pulse-psp-eu image>:PSP_GAME/USRDIR/Data.wad \
    'Data\Environments\16_Track	rack.vex' circuit.pack --psp    # in ports/n3ds
```

The pack is game content and is never committed. Put it beside `psp-circuit.EBOOT.PBP`
(renamed to `EBOOT.PBP`) in one folder.

`cargo-psp` is not on the pinned nightly as released: build it from `rust-psp` revision
`0aeb0b54` (the last before it requires nightly 2026-12-10), outside this repository, and put
it on `PATH`. The `psp` library comes from crates.io: a git dependency would clone all of
`rust-lang/rust` through a submodule.

Copy `EBOOT.PBP` to `ms0:/PSP/GAME/OAG/` on a memory stick of a PSP that runs homebrew, and
start it from the Game menu.

`physics/` runs the three committed physics rows on the PSP, one craft, and times them;
`build-hw-sqrt.sh` builds it with the Allegrex's `sqrt.s` in a patched copy of `libm`.

Two things any PSP program here has to keep to:

- The `psp` crate's allocator asks the kernel for a block per allocation, and thousands of
  small ones fail. Put many small buffers into one.
- `psp::dprintln!` after `sceGuDisplay` leaves the screen in 32-bit mode; only a display change
  at the next blank brings the 16-bit picture back.

`pulse/` is the game prototype: one craft in Time Trial on one circuit, built by
`build-pulse.sh`. It needs `std-shim/` (a stand-in `std` of `core` and `alloc`, so the engine's
crates build unchanged; `build-psp-std.sh`), `alloc_impl.rs` (an allocator for thousands of
small requests) and `libm-sqrt.patch`. Its folder on the card holds `circuit.pack` and
`ship.pack` (`n3ds-packer --psp`, `--psp --hull`), and `track.vex`, `handling.xml`,
`global.xml`, `replay.bin` from `n3ds-check`. All of those are game content.

`race/` is a Single Race of eight: `oag_raceplay` itself, loaded and ticked as the 3DS port
does it, built by `build-race.sh` against the real `std`. `real-std.py` adds `psp` to the
platform lists of a copy of the toolchain's `std` and gives it a read-only file system
(`std-fs.rs`) and a clock through hooks the program supplies (`race/src/platform.rs`);
`psp-std.py` fits the `psp` crate to it, `memsize.py` asks for the large memory and
`fix-prx.py` repairs the section offsets `cargo psp` gets wrong for this program. Its folder
holds `disc/`, `plans.bin`, `field.bin` (`n3ds-check --bin field`), `circuit.pack`, one
`ship-<team>.pack` per team and `handling.xml`; all of it is game content.
