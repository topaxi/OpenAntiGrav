# Nintendo 3DS prototype

A prototype that answers questions before any backend interface is designed (ADR-0123,
section 3). Its own Cargo workspace: nothing in the main build, gate or release reaches it,
and it is not meant to be merged as it is.

| Folder | What it is |
| --- | --- |
| `scenario/` | the simulation crates on a made-up circuit and the committed determinism scenarios, hashing every tick |
| `host/` | runs the scenario on the desktop |
| `pack/` | the circuit pack's reader and writer: `no_std` + `alloc`, shared sections and one per console |
| `packer/` | host tool: the user's own disc to a pack |
| `app/` | the console programs: `hello`, `sim`, `circuit` |

```sh
# desktop
cargo run --release -p n3ds-host > host.txt
cargo run --release -p n3ds-packer -- <image>:PSP_GAME/USRDIR/Data.wad '<track.vex>' circuit.pack
cargo run --release -p n3ds-packer -- <image>:PSP_GAME/USRDIR/Data.wad '<track.vex>' sky.pack --sky
# console: DEVKITPRO is a devkitPro tree (/opt/devkitpro of `devkitpro/devkitarm:20260610`)
DEVKITPRO=... ./build.sh
```

`sim.3dsx` writes `sdmc:/oag-n3ds/stage2.txt`; lines not starting with `#` must equal the
desktop's.

`circuit.3dsx` reads `circuit.pack` from its RomFS (`ROMFS=<folder> ./build.sh`) or from
`sdmc:/oag-n3ds/`. A holds the camera, L draws without the view test, X without the
visibility sets, START quits. A `bench` file beside the pack (a number: units a frame) makes
it fly four laps first and show their figures. A `.3dsx` with a pack inside is game content.

`drive/` is one craft's Time Trial tick on the engine's own crates, `check/`
(`n3ds-check <image> <folder>`) holds it against the desktop race and records
the replay the console flies, and `drive.3dsx` is the program: its RomFS takes
`circuit.pack`, `ship.pack` (`n3ds-packer ... --hull`), `track.vex`,
`handling.xml`, `global.xml` and `replay.bin`, all from your own disc.
