# How the original spends a PSP frame

What Pulse USA (UCUS-98712, `BOOT.BIN` at `0x08804000`) does per frame, what it does once at
load, and what it leaves out. Static reading in Ghidra, 2026-12-24, plus what earlier pages
had already measured (cited). Nothing was run for this page. Confidence follows the
[rubric](../reverse-engineering/confidence-rubric.md); a static reading stays at 84 or below
unless a disassembled branch or an earlier independent reading settles it.

## The original, ours, what to take over

Ranked by the processor time it probably saves a PSP build. The savings are estimates, not
measurements: our side has one prototype's circuit lap in PPSSPP and a 19 to 22 ms guess for a
full frame's CPU work.

| # | The original | Ours today | Take over | Likely saving | Conf |
| --- | --- | --- | --- | --- | --- |
| 1 | the GE draws frame N while the CPU simulates and records N+1, one frame behind ([1](#1-main-loop)) | the PSP prototype has a two-list mode | the same pipelining, as the default | the smaller of the CPU and GE times, every frame | 80 |
| 2 | scenery draw commands are recorded at load; a frame patches matrices and calls them ([2](#2-drawing)) | the desktop records draws per frame | bake per batch at load, patch only dirty matrices | most of the CPU cost of static scenery | 80 |
| 3 | craft beyond 30 units draw a coarse hull: 315 triangles against 1,130 (Assegai) | the desktop switches by LOD group; the PSP pack was not checked | apply the LOD groups in the PSP draw | GE time: about 800 triangles per distant craft | 85 |
| 4 | a shadow's silhouette index list is rebuilt only when a face turns over ([3](#3-craft)) | shadows not on the PSP yet | cache the list, keyed on the facing bytes | most of the shadow's index work | 70 |
| 5 | sound mixes on its own thread with `sceSas` voices and ATRAC3+ ([6](#6-sound-and-the-second-processor)) | software mixer (`oag-audio`) | `sceSas` for voices, `sceAtrac` for music | the mixing and music-decode cost, unmeasured | 70 |

Already the same in our code, so nothing to take: the speed-gated single hover probe
(`crates/physics/src/hover.rs`, `FAST_PROBE_SPEED`), the one-driver-a-tick AI round-robin
(`crates/ai/src/original/field.rs`) and a collision broadphase (`crates/physics/src/collide.rs`,
a BVH where the original sweeps and prunes).

## 1. Main loop

`Game_MainLoop` (`0x08807244`) runs, per iteration: `sceKernelDelayThread(100)`,
`Game_UpdateFrame` (`0x08804978`), `Game_RenderFrame` (`0x08804ad4`), `Gfx_PresentFrame`
(`0x0891e1b8`), `Gfx_FlushRenderManager` (`0x0891e3c0`). See
[`main-loop.md`](../ghidra/functions/psp-pulse-usa/main-loop.md).

- **The step is variable**: `dt` from the system clock, clamped to 0 to 0.067 s; the
  fixed-step globals are never written ([frame pacing](frame-pacing.md), confidence 88).
- `Game_RenderFrame` waits a semaphore, opens a called list at `0x08adb320`, walks the scene
  tree (`SceneNode_SubmitTree`, `0x08944160`), where nodes only **enqueue**, and closes it.
- `Gfx_FlushRenderManager` compiles dirty state lists (`0x0891e054`), ages the EDRAM list
  cache (`0x0892bbcc`), opens the direct list (a 384 KB buffer), sorts the queue
  (`Gfx_CompareQueueKeys`, `0x0891ddec`, a plain key difference) and calls each entry's draw
  callback.
- **The GE runs beside the CPU.** The direct list is enqueued with a stall address that
  `Gu_DrawArray` (`0x08810e98`) and `Gu_CallList` (`0x08810598`) advance, so the GE starts at
  the first draw. Nothing waits after the flush: `Gfx_PresentFrame`, on the *next* iteration,
  calls `sceGeDrawSync` first, then waits for vblank (`sceDisplayWaitVblankStartCB`, two
  vblanks per frame while racing, no catch-up), then swaps. So frame N is drawn while frame
  N+1 is simulated and recorded. Confidence 80: one static path; a debug flag (`0x08abf5da`)
  can force a sync after the flush, and no write to it was found.
- Per-frame vertices come from the top of the same 384 KB buffer, growing down
  (`Gfx_AllocDrawScratch`, `0x0891eaec`), and are written uncached.
- **No clock is set.** The only `scePower` import is `scePowerRegisterCallback` and no `sceMe`
  module is imported, so the game runs at the launcher's clock, 222 MHz by default.
  Confidence 75: the disc's other modules were not searched.
- **Threads** (from the `sceKernelCreateThread` sites; a lower number is a higher priority):
  the main thread 0x29 (with VFPU), `async_load` 0x20, `Atrac3_Play` and `ThreadBGM` 0x12,
  the sound output thread, a loading screen and a reset watchdog 0x10. Movies and networking
  have their own. Simulation and drawing run on the main thread. Confidence 75.

## 2. Drawing

**At load** (confidence 80): `Vex_LoadModel` (`0x08912b80`) builds draw data (`0x08912018`),
batch sets per layer (`Mesh_BuildLayerBatchSets`, `0x0892eda4`) and per-mesh lists
(`Mesh_CompileDisplayLists`, `0x0890fad8`). `Mesh_CompileBatchSet` (`0x0892f35c`) sorts its
batches and records the commands twice, once to measure and once into an exact allocation. A
mesh absorbed into a batch set records no list of its own. See
[`mesh-draw.md`](../ghidra/functions/psp-pulse-usa/mesh-draw.md).

**Per frame** (`Mesh_DrawBatchSet`, `0x0893021c`, confidence 80):

- world matrices are rewritten in place only for nodes flagged dirty, then written back;
- texture transforms update for animated meshes only;
- a texture's bind list is rebuilt only when its level bias moved by more than 0.2;
- the recorded list is called. A static batch costs the CPU almost nothing.

**Lists live in EDRAM** (confidence 75). A list is copied on first use into a cache of about
536 KB (`EDRAM + 0x179600` to `0x1fc000`, best fit, 64-byte aligned, allocator `0x0892b9b8`);
each frame `0x0892bbcc` evicts blocks unused for more than a frame. Up to 150 shared state
lists, 192 bytes each, are interned by pass, depth range and bias (`0x0891df48`) and
recompiled only when dirty.

**Order** (confidence 80). The queue holds `{object, key}`, at most 2,000 (`Gfx_Enqueue`,
`0x0891e35c`). Batch sets are queued with a bare layer key (no depth sort); the second mesh
list is keyed by view depth.

**Culling.**

- Sections: a visibility mask, then an 8-corner box test (`Node_TestSectionVisible`,
  `0x0892b638`), no far plane
  ([section view cull](../ghidra/functions/psp-pulse-usa/section-view-cull.md)).
- Meshes: `Mesh_SubmitNode` (`0x0890cc80`) tests a box, and a visible one is then accepted
  without a test for `8 + rand() % 7` frames (disassembly `0x0890ccbc` to `0x0890cd18`,
  confidence 85). Batch sets get no per-mesh test.
- Detail: `LodGroup_SelectChild` (`0x0890be68`) submits one child per group by view depth,
  scaled by the field of view; the others are never walked. Tiers and distances:
  [`vex.md`](../formats/vex.md) (every craft switches at 30 units).

## 3. Craft

- **Hull detail**: tier 0 up close, `lodShape` beyond 30 units (Assegai: 1,130 against 315
  triangles, [`vex.md`](../formats/vex.md), confidence 85). Vertices per tier were not counted.
- **Shadows** (`Shadow_RenderOccluderVolume`, `0x089038c8`, confidence 70,
  [page](../ghidra/functions/psp-pulse-usa/shadow-occluder.md)): a stencil volume built on the
  CPU each frame, for craft hulls and for track occluders. It writes the near and far cap
  vertices and dots every face normal against the direction, and rebuilds the index list only
  when the facing bytes differ from last frame's (double-buffered). A craft shadow takes its
  length from a height already known, with no ray; a track occluder tests five planes. Two
  stencil draws follow.
- **Trail** (`Trail_DrawRibbon`, `0x0892acc8`, confidence 70): drawn only when the ring is
  full. Every frame the CPU rewrites every ribbon vertex in VFPU (20 per ring point per
  layer), then per layer sets a scrolling texture offset and calls a prebuilt index list; the
  front layer issues one draw per segment with a fading stencil value.
- **Flare**: one camera-facing quad
  ([exhaust](../ghidra/functions/psp-pulse-usa/exhaust.md)).

## 4. Simulation

- **VFPU** carries the vector and matrix work seen: craft update (`Ship_UpdateCraft`,
  `0x08849618`), box tests, ray setup, shadow and trail vertices.
- **AI** (`AiManager_Update`, `0x08834b14`,
  [page](../ghidra/functions/psp-pulse-usa/ai-controls.md)): `Ai_Update` (`0x08853a80`) runs
  for every driver every tick; steering and airbrakes are written every tick, thrust and lane
  choice only on the driver's round-robin tick (one driver a tick, the counter wraps at
  eight).
- **No cheaper path for distant opponents** was found: no distance test in the bodies of
  `Ai_Update` or `AiManager_Update`. Their callees and the physics step were not all read.
  Confidence 55.
- **Ray casts per craft per tick** (confidence 80):
  - hover (`Ship_CastHoverProbes`, `0x08849ed4`): at a speed up to 50 two rays (loop from
    `0x0884a304`); above it one ray (`0x0884a160`), the second probe's hit derived from the
    first, and the second cast (`0x0884a2f4`) only when the first misses. Speed is the forward
    component cached at craft `+0x2ec`;
  - one magfloor ray;
  - one swept ray in `Body_StepWorld` (`0x0884f70c`) when the body moves.

  Game mode 6 uses a four-corner hover instead. The AI casts none of its own:
  `Collision_SweepSegment` (`0x0883198c`) is called by the camera and projectiles.
- **A ray** (`Collision_RaycastWorld`, `0x08816ac0`) is cut into `floor(length / 100) + 1`
  pieces; each queries the world sweep-and-prune, and the walk stops at the first piece with a
  hit. Each candidate mesh has a second sweep-and-prune over triangle boxes
  ([collision](../ghidra/functions/psp-pulse-usa/collision.md)).

## 5. HUD

`Hud_Update` (`0x0881bf50`) updates each enabled widget, picked by a flag word, every frame.

- Images rebuild their vertices in per-frame scratch on each draw (`0x088a7a5c`), including
  colour ramps. Confidence 75.
- Text builds its glyph quads on draw (`Text_BuildGlyphQuads`, `0x08919cf8`) and drops
  off-screen glyphs. `Text_Draw` (`0x088ce668`) also keeps a copy of the quads and a small
  list, refreshed when a key of position, colour and size changes, and calls it to repeat the
  text as offset layers. Confidence 60: whether unchanged text skips the rebuild was not
  settled.

## 6. Sound and the second processor

- The sound output thread (`Audio_OutputThread`, `0x0898ca54`) advances the sequencer, commits
  voices and calls `sceSasCore` per 256-sample grain, eight grains to a buffer, then blocks on
  output. Its priority (0x10) is above the game's. Confidence 75.
- Music is ATRAC3+ through `sceAtracDecodeData` (one call site, `0x0893b738`) on its own
  thread; movies go through `sceMpeg`.
- That these libraries do their work on the Media Engine is PSP platform knowledge, not
  something read in this binary. No Media Engine module is imported by the game itself.

## Not read, and how to read it

- **Texture swizzling and EDRAM placement**: follow `Texture_BuildBindList` (`0x08928d4c`) and
  `Texture_PrepareForDraw` (`0x08928174`) back to the loader; look for `sceGeEdramGetAddr` and
  the texture-mode swizzle bit.
- **Fog per frame**: the callers of `Gu_Fog` (`0x08811748`).
- **Clock in other modules**: search the disc's `.prx` files for `scePowerSetClockFrequency`.
- **Live counts** (rays per tick, draws and list calls per frame, milliseconds in
  `sceGeDrawSync`): breakpoints on `0x08816ac0`, `0x08810e98`, `0x08810598` and `0x0891e1b8`
  in PPSSPP.
