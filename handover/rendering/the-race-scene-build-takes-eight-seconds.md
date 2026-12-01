---
status: blocked-hardware
titles: [all]
updated: 2026-09-25
summary: "Run the Deck command for the race scene build and put its tables on the doc page, then delete this thread"
categories: [rendering, tooling]
---

# The race scene build no longer freezes the loading screen, and on a desktop it no longer takes seven to eight seconds either

2026-09-25. The loading screen froze for eight seconds before every race
because the race scene was built inside one frame of it. That build now runs
on a `race-build` thread and the loading screen animates through it (user
confirmed live on the desktop). The build itself was then found to spend
almost all of that time re-parsing and re-translating one WGSL shader once
per drawable; sharing the module and caching pipelines by their descriptor
cut it from 7.2-8.1 s to 195-372 ms on a desktop, measured on Pulse PSP, PS2
and Wipeout HD Fury. Measurements, the before/after tables and the worker
layout are in
[race-load-transition.md](../../docs/architecture/race-load-transition.md).

## Open

- **The pipeline cache's key leaves out the pipeline layout and the vertex
  buffer layout.** Both are safe today only because `mesh_render::build`
  builds the same four bind group layouts and the one `GpuVertex` layout on
  every call, and wgpu treats bind group layouts with identical entries as
  compatible. A change that gives some drawables a different bind group set or
  vertex format must add it to `pipeline_cache::Key` in the same change, or a
  cached pipeline is handed to a drawable it does not fit.
- **The Steam Deck is unmeasured.** It is where the report came from, and it
  is the only thing left open on this thread - the desktop build time below
  is fixed. After `just deploy deck`, from a Desktop Mode terminal:
  `~/Desktop/OpenAntiGrav-x86_64-portable.AppImage ~/.local/share/oag/images/pulse-psp-eu.chd --no-audio --measure-race-load 2`,
  and again with `~/.local/share/oag/images/hdfury-ps3-eu-dec.iso`. Record the
  printed tables on the doc page; delete this thread once they land, the
  desktop side of it is done.
- **`RaceStage::warm_up` warms `Shadows::Blob` and `MotionBlur::Off` only.**
  A player on shadow maps or motion blur compiles those pipelines on the first
  frame that uses them. No spike showed at the default settings; measure with
  those settings on before acting.
- **Escaping a race back to the menus costs about 80 ms on the frame thread**
  (`escape` plus `open_menus`), seen as the interval before the second run's
  first loading frame. It is the race-to-menu direction, outside this thread's
  transition.

## Next Steps

1. Run the Deck command above and put its tables on the doc page, then delete
   this thread - everything else on it is done.
