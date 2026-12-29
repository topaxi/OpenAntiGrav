# How the original spends a PSP frame

What Pulse USA (UCUS-98712, `BOOT.BIN` at `0x08804000`) does per frame, what it does once at
load, and what it leaves out. Static reading in Ghidra, 2026-12-24, plus what earlier pages
had already measured (cited). [The rate on a console](#7-the-rate-on-a-console) and
[the instruction counts](#8-instructions-per-part-the-original-beside-ours) were measured with the
game running. Confidence follows the
[rubric](../reverse-engineering/confidence-rubric.md); a static reading stays at 84 or below
unless a disassembled branch or an earlier independent reading settles it.

## The original, ours, what to take over

Ranked by the frame time it probably saves a PSP build. The savings are estimates. "Ours
today" is the PSP prototype of 2026-12-24, since grown into `ports/psp`; its figures there are a circuit lap
on a PSP-3000 and a race in PPSSPP, and its full-race CPU figure (19 to 22 ms) is an estimate.

| # | The original | Ours today (PSP prototype) | Take over | Likely saving | Conf |
| --- | --- | --- | --- | --- | --- |
| 1 | the GE draws frame N while the CPU simulates and records N+1, one frame behind ([1](#1-main-loop)) | the circuit viewer has two-list laps; the race build waits for the GE (synced) | two lists in the race build | frame time, not CPU time: up to the GE's share, estimated 7 to 11 ms at 333 MHz | 80 |
| 2 | scenery draw commands are recorded at load; a frame patches matrices and calls them ([2](#2-drawing)) | geometry is converted at load, the GE list is rebuilt every frame (3.4 to 4.7 ms in PPSSPP) | record once per batch, call the list, patch only dirty matrices | most of the scenery's share of that build | 80 |
| 3 | every craft beyond 30 units draws a coarse hull: 315 triangles against 1,130 (Assegai) | the disc route draws the finest scenery tier only; craft tiers not checked | apply the LOD groups | GE time: about 800 triangles per distant craft | 85 |
| 4 | sound mixes on its own thread with `sceSas` voices and ATRAC3+ ([6](#6-sound-and-the-second-processor)) | no sound in the prototype; the desktop mixes in software (`oag-audio`) | `sceSas` for voices, `sceAtrac` for music, from the start | the mixing and music-decode cost, unmeasured | 70 |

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
  calls `sceGeDrawSync` first, then waits for vblank (`sceDisplayWaitVblankStartCB`, one
  vblank per frame while racing and two in menus,
  [frame pacing](frame-pacing.md), no catch-up), then swaps. So frame N is drawn while frame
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
  CPU, for craft hulls and for track occluders. Each drawn node writes its near and far cap
  vertices. A node that passes an update test also dots every face normal against the
  direction, and rebuilds its index list only when the facing bytes differ from last time
  (double-buffered). A craft shadow takes its length from a height already known, with no ray;
  a track occluder tests five planes. Two stencil draws follow. Which craft get a shadow was
  not traced.
- **Trail** (`Trail_DrawRibbon`, `0x0892acc8`, confidence 70): drawn only when the ring is
  full. Every frame the CPU rewrites every ribbon vertex in VFPU (10 per ring point per
  layer), then per layer sets a scrolling texture offset and calls a prebuilt list; the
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
  Confidence 55. `Ai_Update` has one more per-driver block, behind a byte at its word `0x220`,
  whose callees were not read.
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
- Text rebuilds its glyph quads on every draw (`Text_BuildGlyphQuads`, `0x08919cf8`, reached
  from all three draw branches of `Text_Draw`, `0x088ce668`, with no changed-value test) and
  drops off-screen glyphs. The copy it keeps, keyed on position, colour and size, serves only
  the offset layers that repeat the text. Confidence 80.

## 6. Sound and the second processor

- The sound output thread (`Audio_OutputThread`, `0x0898ca54`) advances the sequencer, commits
  voices and calls `sceSasCore` per 256-sample grain, eight grains to a buffer, then blocks on
  output. Its priority (0x10) is above the game's. Confidence 75.
- Music is ATRAC3+ through `sceAtracDecodeData` (one call site, `0x0893b738`) on its own
  thread; movies go through `sceMpeg`.
- That these libraries do their work on the Media Engine is PSP platform knowledge, not
  something read in this binary. No Media Engine module is imported by the game itself.

## 7. The rate on a console

A PSP running the original was filmed on 2026-12-24 at 60 video frames a second, the firmware's
game clock on "Default", which launches a game at 222 MHz.

- **The countdown with eight craft on the grid runs at 40 pictures a second**, two pictures in
  three vblanks. Confidence 85 for that stretch.
- **While driving among opponents** the same period of three video frames stands out in some
  stretches, so the rate drops there too. Not in all of them, and the share of the race was not
  counted.
- **No stretch was shown to hold 60.** That is not a finding that none does: the method sees a
  repeating drop, and a stretch without one is only unproven.

Method: the shift of a lit board beside the track was measured from one video frame to the next.
In the countdown it goes 0.9, 2.3, 3.3 video pixels and starts over, for about 100 video frames;
a picture on every vblank of an evenly moving board would give no such period. In an earlier film at 30 video frames a
second the steps also repeat every three frames, which alone could have been an uneven scroll of
the board.

It agrees with the present path (section 1): one vblank is asked for and a late frame is shown at
the next blank without catching up, so the rate falls in heavy scenes instead of locking to 30.
Not measured: the rate at 333 MHz, and whether the processor or the GE is late.

## 8. Instructions per part, the original beside ours

Measured 2026-12-25 in PPSSPP: executed CPU instructions per part for Pulse USA and for our PSP
race build, on Moa Therma (`03_Track`) and Outpost 7 (`07_Track`), forward, Venom, eight craft,
weapons on, the player's craft flown by each program's Autopilot. These are cost figures only:
an Autopilot run says nothing about physics.

**Instructions are not cycles.** One VFPU instruction can do four lanes, and cache misses,
uncached writes and FPU stalls do not show. Nothing HLE emulates is counted: the GE's drawing,
`sceSas` mixing, `sceAtrac`, the kernel. The original makes about 1,000 syscalls a step, ours
about 130 to 150. Both sides' clocks (222 or 333 MHz) do not enter.

### Method

- A private PPSSPP 1.20.4 (the release tag, built locally, not part of this repository) with the
  CPU core set to Interpreter and function replacements off. A counter in the interpreter adds
  one per executed instruction, per guest thread, under a shadow call stack (`jal`/`jalr` push,
  `jr ra` pops). Annulled branch-likely slots are not executed and not counted.
- A window is 300 pictures of the original (marker `Game_UpdateFrame`, `0x08804978`) or 300
  simulation ticks of ours (marker `Race::tick`), with our build held at one tick a picture.
  Four windows a boot, two boots, per circuit and side: 8 windows a cell, all from the first
  lap's early part.
- Setup: ours ran with difficulty `elite` and team Assegai. The original ran whatever its profile
  held; the craft on screen looks the same, and team and difficulty were not verified.
- Original: a function's group is that of its nearest ancestor with a name in
  [`names.tsv`](../ghidra/functions/psp-pulse-usa/names.tsv). Ours: the DWARF inline chain of each
  address (line tables only, which leave the code as built), library leaves shared out by caller.
- Checks: in every window the call tree, the flat per-address counts and the total are equal;
  our marker's entry count is 300 in 300 ticks; two boots agree within about 10 %. **Not done:**
  a run with counting off compared by state hash, and a comparison against our program's own
  time table (its parts are time, and its spans do not match these groups).
- The original in this emulator runs at one step every 1/60 s (mean of `dt` read 150 times:
  0.01670 s on 03, 0.01665 s on 07). A console shows 40 pictures a second in the countdown
  ([section 7](#7-the-rate-on-a-console)).

Confidence: the totals and the counter itself 90; the split of the original into groups 80; of
ours 75 (inlining, and library calls shared out by caller).

### Per step and picture

Thousands of instructions, mean over 8 windows with the range. The original takes one step a
picture. All threads are summed. The main thread holds all but: the original's sound timer
thread, 27 (03) and 36 (07), and its ATRAC3 thread, under 1; ours' `oag_sound` thread, about 1.
Ours here is one tick plus one picture, built from `a91f718663` (the fork-circuit
progress search repaired).

| Part | Original 03 | Ours 03 | Original 07 | Ours 07 |
| --- | ---: | ---: | ---: | ---: |
| collision (with the craft cage and pads) | 385 [324-433] | 303 [278-336] | 543 [429-595] | 291 [276-310] |
| physics | 65 [62-67] | 80 [78-82] | 68 [65-74] | 78 [77-80] |
| AI | 77 [60-85] | 72 [67-77] | 83 [75-89] | 61 [57-66] |
| progress and standings | 5 [4-9] | 69 [68-71] | 6 [4-12] | 98 [92-116] |
| weapons | 9 [8-12] | 1 [0-4] | 10 [9-12] | 0 |
| sound | 55 [42-64] | 217 [209-222] | 73 [62-87] | 222 [217-231] |
| HUD | 127 [122-140] | 113 [92-139] | 131 [124-145] | 128 [95-154] |
| effects (trail, exhaust, shadow) | 63 [37-89] | 144 [49-236] | 141 [99-222] | 139 [66-206] |
| scene and drawing | 272 [183-316] | 427 [391-497] | 319 [270-344] | 503 [428-580] |
| rest | 56 [52-63] | 96 [74-114] | 67 [64-75] | 97 [78-111] |
| **total** | **1,114 [1,028-1,201]** | **1,523 [1,322-1,662]** | **1,442 [1,313-1,544]** | **1,616 [1,529-1,759]** |

- **The original's step costs more on 07 than on 03**, about 1.3 times: collision (+160), effects
  (+80) and drawing (+50). Confidence 85.
- VFPU: 8 to 10 % of the original's instructions, none of ours. Scalar FPU: about 9 % of the
  original's, 25 to 28 % of ours.
- Before the progress repair (build of `071573652d`) ours was 1,642 on 03 and 2,691 on 07, with
  1,100 of 07's in progress and standings.

### Per second of race

Ours steps 60 times a second whatever the picture rate, and in these windows its tick part is
798 (03) and 806 (07) thousand, its picture part (with the frame loop) 726 and 810. The
original's cost is one step per picture; its sound thread (27 to 36 thousand a step) runs on
time and is held at 60 a second below. Millions of instructions a second:

| | at 60 pictures | at 40 | at 30 |
| --- | ---: | ---: | ---: |
| Original 03 | 67 | 45 | - |
| Ours 03 | 91 | 77 | 70 |
| Original 07 | 87 | 58 | - |
| Ours 07 | 97 | 81 | 73 |

At 60 pictures ours executes about 1.37 times the original's instructions on 03 and 1.12 times
on 07. The original at 30 is not given: it was not seen there.

### Where ours spends more

Ranked by the excess per step and picture on 03 and 07. Causes named below were read in our
source and in the call counts; what became of them is under [After the savings](#after-the-savings).

| # | Excess (03 / 07) | Where | Cheapest next step | Conf |
| --- | --- | --- | --- | ---: |
| 1 | sound, +160 / +150 | `TravelVoices::follow` (`crates/sound/src/sfx/travel.rs`) asks `Banks::limits` and `Banks::program`, each a `BTreeMap` lookup, for every slot on every tick before it knows whether anything flies: about 1,000 lookups and 93 thousand instructions a tick. `exp2` of the engine pitch goes through software `f64` (`__muldf3`, about 10) | leave early for an empty slot with nothing to follow, or look the cue up once a tick | 85 |
| 2 | drawing, +155 / +185 | texture binds in `Circuit::bind` (`ports/psp/race/src/disc.rs`), 90 to 140, where the original calls lists recorded at load ([section 2](#2-drawing)). `u64` to `f32` conversions in the gantry clock's counting loop (`ReleaseWindow::ticks_inside`), about 500 a picture, 35 to 40 | count in `u32` in that loop; then record each texture's bind as a list | 75 |
| 3 | progress, +64 / +92 | `Course::fix` and the along-course searches; the original keeps a cursor a craft | read what `Course::fix` searches each tick | 55 |
| 4 | rest, +40 / +30, and `memcpy` in every group (about 100 in all) | the largest single caller is `Race::tick_body`, about 50 copies and 22 a tick | find the large by-value moves in the tick | 60 |
| 5 | effects, +80 / 0 | `craft_shadow` 60 to 75, `shadow_occluder` 20 to 25, the exhaust ribbon (about 17) with a `powf` a segment (about 17 to 20 more) | the range between windows is wider than the gap: compare the same view before acting | 50 |

Where ours spends less: collision (about 80 on 03, 250 on 07), AI and weapons.
Ours may also draw less (not compared effect by effect).

### After the savings

Counted 2026-12-26 in the port's own processor model
([`ports/psp/tools`](../../ports/psp/tools/README.md)), not in PPSSPP: lap 1, eight craft, weapons
on, one tick and one picture, the sound thread with it. The two counters are near each other on the
same program: the build before the savings is 1,513 here on 03 where the table above has 1,523, and
1,641 on 07 for 1,616.

| | Original | Ours before | Ours now | Time now, by the model |
| --- | ---: | ---: | ---: | ---: |
| `03_Track`, thousand instructions | 1,114 | 1,513 | 1,072 | 14.5 to 11.6 ms |
| `07_Track` | 1,442 | 1,641 | 1,188 | 15.3 to 12.3 ms |

At the console's own pace the model has lap 1 at 59.8 pictures a second on 03 (before 49.7) and 59.6
on 07 (before 43.8). The worst second's work, ticks and picture build, is a mean of 15.6 ms on 03
(before 29.3) and 16.8 on 07 (before 29.5), so on 07 one second still drops pictures. Confidence 85
in the instructions, 60 in the times: a console has not run this build.

What the ranking above came to:

- **Sound**: `TravelVoices::follow` looks only at the projectile slots in use.
- **Drawing**: what sets a texture is a list written once, as the original's; the gantry clock's
  window is reckoned instead of counted; whether a piece is in sight is asked of a small table.
- **Copies**: a tick copied eight seats of 824 bytes for one person and an exhaust ribbon of 1,540
  bytes twice a craft.
- **Effects**: the exhaust's two powers are worked out once for each whole age.
- Not in the ranking: the collision tree's walk needs no stack
  (about 30 thousand instructions a step), and full scans of the
  128 projectile slots, five a tick and one for each armed opponent, are gone.

Tried and dropped: `opt-level = "s"` for the whole program is slower, and for the simulation crates
alone, or level 2, no different from the usual spread between two placements of the code.

## Not read, and how to read it

- **Texture swizzling and EDRAM placement**: follow `Texture_BuildBindList` (`0x08928d4c`) and
  `Texture_PrepareForDraw` (`0x08928174`) back to the loader; look for `sceGeEdramGetAddr` and
  the texture-mode swizzle bit.
- **Which craft get shadows**: find what sets node `+0x84` and what enables the shadow node.
- **`Ai_Update`'s flagged block**: find the writers of that byte, then read
  `0x08856d1c` to `0x08856e68`.
- **Fog per frame**: the callers of `Gu_Fog` (`0x08811748`).
- **Clock in other modules**: search the disc's `.prx` files for `scePowerSetClockFrequency`.
- **Live counts** (rays per tick, draws and list calls per frame, milliseconds in
  `sceGeDrawSync`; [section 8](#8-instructions-per-part-the-original-beside-ours) has instructions, not these): breakpoints on `0x08816ac0`, `0x08810e98`, `0x08810598` and `0x0891e1b8`
  in PPSSPP.
