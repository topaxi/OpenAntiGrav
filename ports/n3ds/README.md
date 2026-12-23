# Nintendo 3DS prototype

A prototype that answers questions before any backend interface is designed (ADR-0123,
section 3). Its own Cargo workspace: nothing in the main build, gate or release reaches it,
and it is not meant to be merged as it is.

`scenario/` runs the simulation crates on a made-up circuit and the committed determinism
scenarios, hashing every tick; `host/` runs it on the desktop, `app/` on the console.

```sh
# desktop
cargo run --release -p n3ds-host > host.txt
# console: DEVKITPRO is a devkitPro tree (/opt/devkitpro of `devkitpro/devkitarm:20260610`)
DEVKITPRO=... ./build.sh
```

Copy `sim.3dsx` to `sdmc:/3ds/` and start it from the homebrew launcher. It writes
`sdmc:/oag-n3ds/stage2.txt`; lines not starting with `#` must equal the desktop's.
