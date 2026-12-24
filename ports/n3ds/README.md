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

`race.3dsx` is the game: a Single Race behind a menu of circuit, team, speed class and weapons. The
program holds no game data. It reads one folder, which `convert` writes from your own disc,
from `sdmc:/oag-n3ds/` (or from its RomFS in a test build), and refuses a folder of another
format version.

```sh
cargo build --release -p n3ds-packer
target/release/convert <pulse-psp image> <folder> 16_Track,03_Track Assegai,Feisar VENOM,FLASH
```

Circuits, teams and classes are the disc's own ids; the first of each is what the menu opens
on. A speed-plan file is written for each circuit, class, team and weapons setting, because a
race refuses plans learned for another.
