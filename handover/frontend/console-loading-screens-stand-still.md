---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-30
summary: "PSP and 3DS show the loading screen as a still; Pulse's wave and Pure's activity bars do not move there"
categories: [frontend, rendering]
difficulty: hard (35)
---

# The consoles' loading screens stand still

## Open

A race load on both consoles paints the desktop's loading screen once
(`n3ds_drive::loading` decides what it shows; `ports/psp/race/src/front/loading.rs` and
`ports/n3ds/app/src/loading.rs` draw it). The desktop moves two things the consoles do not:

- **Pulse's wave.** The walk, ramps and quads are `oag_render::loading` (`crates/render/src/loading.rs`:
  `Wave`, `columns`, `quads`, `slew_toward`), reading constants from `oag_pulse::loading`. Seed, heartbeat
  and 30 Hz pacing are in `crates/game/src/loading.rs`. The glow strip and its stereo depths are named by
  `oag_title::loading::Wave`. Law: `docs/ghidra/functions/psp-pulse-usa/loading-screen.md`.
- **Pure's activity bars.** `crates/game/src/loading/bars.rs`, drawn by `loading/layout.rs`. Law:
  `docs/ghidra/functions/psp-pure-eu/loading-screen.md`.

On the PSP the program sends no draw list while a race loads: the load is on the main thread and the
race's textures are copied into video memory by the processor. A mover would be the only GE user. That was
read from the code, not measured. On the 3DS `Gpu::loading` covers the whole load and citro3d is used
from one thread, the loader's.

The 3DS thus has two ways to the screen: the GPU one, which the loader holds for the whole load, and
the CPU's framebuffer, which a second thread could write beside it.

Also open on the still screen:

- A 3DS folder with one circuit shows no screen on Next Race: the pick does not change, so no pictures
  reload (`ports/n3ds/app/src/race.rs`). The desktop shows one. Read in the code, not seen.
- On a real PSP (2026-12-30) painting the screen took 593 ms before a Pulse load of about 12 s and 988 ms before
  a Pure load of about 11 s.
- On the PSP, painting the screen adds about 0.3 s before a Pulse race load and 0.5 s before a Pure one
  (PPSSPP; the load itself takes as long as before). Where that time goes is not measured.
- `cargo test -p n3ds-drive -p n3ds-packer` in one run does not compile the drive's `port_camera` test
  (the two packages' features unify); `-p n3ds-drive` alone passes. Cause beyond that not read.

## Next Steps

1. Move the wave walk into `oag-ui-screens`, without `wgpu`, with the constants injected through
   `oag_title::loading::Wave`; give it a path that allocates nothing per frame (`columns` and `quads`
   return `Vec`). The bars move with it. Desktop stills stay byte-identical.
2. PSP (a proposal, untried): a thread above the loader's priority with its own GE list and fixed buffers,
   restoring the wave's band from a clean copy of the picture, as the original has a loading thread. The
   allocator serves one thread. Cost of 240 columns at 30 Hz is not measured.
3. 3DS (a proposal, untried, unsure): a thread that writes the band into the top framebuffer by CPU and
   presents it, never touching citro3d. Both eyes get the same picture, flat. Else yield points inside the
   load (uneven), or stay still.
4. Measure the load time and the lowest free memory before and after on each console.
