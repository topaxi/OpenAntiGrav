# ADR-0123: The engine owns what is drawn, and wgpu draws it

## Status

Superseded in part by [ADR-0133](0133-a-port-draws-the-engines-data-with-its-own-renderer.md) (2026-12-23): steps 6 to 8, section 5 and the `Backend` trait.

**Accepted for steps 1a and 1b only** (2026-12-17). Steps 2a to 4 stay proposed and need a new
decision, taken with the numbers of 1a and 1b in hand. If they are accepted this **supersedes one clause of
[ADR-0001](0001-rust-workspace-and-wgpu.md)**: "wgpu for rendering" as the single abstraction the
whole engine writes against. The rest of ADR-0001 stands, and wgpu stays the only backend.

## The decision on one screen

**Do four steps (six lanes), then stop.** The engine gets its own types for *what* is drawn: pixel formats and
blends, materials, and the list of draws a view decided. wgpu keeps everything about *how*:
devices, buffers, pipelines, bind groups, passes, and the whole of `oag-post`.

**Do not wrap wgpu now.** A wrapper would mean rewriting most of 6,631 references in 240 files, and
without a second backend it buys nothing a player or a contributor would notice.

| | Steps 1 to 4 (recommended) | Full wrapper (steps 5 to 8) |
| --- | --- | --- |
| Size | S + M + L + L + M + L (50) | six or more L lanes (30) |
| Gain without a second backend | Real, listed below | Close to none |
| Frame time | Must be equal; most of the work is at build time | About 0.01 ms a frame on a desktop in a toy model, unproven in the engine |
| When | When the maintainer picks them | Only with a named milestone for a second backend |

(Sizes are the handover scale: XS, S, M half a day, L a day. Numbers in brackets are confidence,
0 to 100.)

**The gain of steps 1 to 4 if a second backend never comes:**

1. **A material stops being a magic float.** 42 shader programs are picked today by a float in a
   uniform row (`glow_program > 30.5 && < 31.5`). As a Rust enum, a missing case is a compile error.
2. **The shader drops code it cannot drop today.** A mask tells the driver which programs a circuit
   uses. 22 programs are tested by a plain float compare that skips the mask, and four more share its
   last bit. So a circuit's shader keeps all 22 as soon as it uses any program. The mask saved 8 % of
   a frame on the Deck at 1080p for the programs that do go through it. What the 22 cost is not
   measured. This one is step 1a, and it needs nothing else from this ADR.
3. **"What did this view draw?" gets a test without a GPU.** Today the list holds references to GPU
   objects, so it cannot be built without a device.
4. **One description for effect pipelines** in place of 14 hand-written ones.

**The price:** six lanes that add nothing a player sees, and a second name for formats and blends.
**If only part is wanted, take steps 1 and 2.** Step 4 is the weakest.

## Context

ADR-0001 says that if wgpu proves wrong, "the renderer is one crate". That is no longer true: nine
crates name wgpu. Since 2026-12-13 `just check-wgpu-reach` stops the number from growing. It does
not say where the line should be. This ADR does.

The counts, their method and the commands are in
[render-interface-census.md](../render-interface-census.md). What decides the shape:

- **The split already half exists.** `oag-mesh`'s data half (`crates/mesh/src/mesh/`, 35,306 lines)
  holds 18 wgpu references. Its GPU half (`mesh_render/`) holds nearly all the rest.
- **A material belongs to a draw.** Today it is packed into every vertex. Over 20,112 draws of eight
  circuits and one hull (HD, 2048, Pulse), no draw carries two materials.
- **The render pass is already a list.** `oag-raceplay`'s `prepare_view` makes every choice and
  returns a `ViewPass` with a `DrawList`; a `Recorder` records it. Six things keep it from being
  plain data: the target view, the timestamps, `&Drawable`, the effects' `Drawer` handles, the
  ghost's hull and a callback that takes a `wgpu::RenderPass`.
- **The cost is inside wgpu, not in front of it.** Finishing the encoder is 40 to 50 % of a view's
  CPU ([render-bench.md](../../tools/render-bench.md)). An engine layer cannot make that cheaper; it
  can only avoid making it worse.
- **wgpu's churn is cheap.** Going to 31.0.0 changed 11 Rust files, 124 lines added. The trunk pin
  before it changed 155 files, 232 lines. This is no argument for a wrapper.

## Decision

### 1. Where the line is

| Side | Holds | Today |
| --- | --- | --- |
| **Scene construction.** Plain data, no device, testable anywhere | geometry as bytes, materials, which draws, their order, cameras, per-view constants | `mesh/`, the decisions in `prepare_view`, `oag-hud` and `oag-ui`'s `Draw` lists |
| **GPU execution.** Names wgpu freely | pipelines and their cache, bind groups, uploads, encoders, passes, the post chains, WESL | `mesh_render/`, `oag-render`, `oag-post`, `oag-gpu`, the recorders |

The pattern is the one `oag-hud` and `oag-ui` use: the decision is a list of values, and something
else draws it. **The line is crossed once per view with a whole list, never once per draw.** Bindless
tables, immediates, dynamic offsets, the split finish and pass timestamps stay behind it.

### 2. The interface

A sketch, not a final API. It already holds what the three paper cases below corrected. Steps 1 to 4
build the first four blocks; the last needs a second backend.

```rust
// Resources: names for things the backend holds. Never a wgpu type.
pub struct Id<T> { index: u32, generation: u32, kind: PhantomData<T> }
pub enum TexelFormat { Rgba8, Bc1, Bc2, Bc3, Bc7, R16Float }
pub struct Blend { pub colour: BlendTerm, pub alpha: BlendTerm }

// Geometry: today's `Model`, once it holds no wgpu type.
pub struct Geometry { pub vertices: Vec<GpuVertex>, pub indices: Vec<u32>, pub draws: Vec<DrawCall> }
pub struct DrawCall { pub range: Range<u32>, pub material: MaterialId, pub layer: u32 }

// Materials: what a surface is, in the words of the recovered program.
pub struct Material {
    pub surface: Surface,            // one variant per recovered program
    pub reflection: Reflection,      // None, HullProbe, Window, WindowFresnel
    pub glow: Glow,                  // what it writes for the bloom
    pub zone: ZoneRole,              // graded, exempt, track, scenery
    pub lighting: Lighting,          // which of ambient, sun, prelit, rig it takes
    pub blend: Option<Blend>,
    pub alpha_test: Option<f32>,
}
pub enum Surface {
    Lit,
    AddPicture { tint: [f32; 3], mask: Mask },
    Water(WaterParams),
    ShipPaint { reflect: f32, exponent: Option<f32> },
    Pad { class: PadClass, tint: [f32; 3] },
    // ...
}

// Draw submission: what one view decided.
pub struct ViewPlan {
    pub projection: Mat4, pub view: Mat4,    // whole matrices: a mirror flips, a water plane cuts
    pub lighting: ViewLighting,              // sun, prelit scale, fog: a reflection has its own
    pub viewport: Rect,
    pub writes: TargetId,                    // a name one view writes ...
    pub reads: Vec<TargetId>,                // ... and another reads
    pub steps: Vec<Step>,
}
pub enum Step { Mark(&'static str), Draw { what: DrawId, list: List }, Depth(f32, f32), Effects(EffectsPlan) }

// Frame lifecycle: only with a second backend (steps 5 to 8).
pub struct FramePlan { pub targets: Vec<TargetDesc>, pub passes: Vec<Pass> }
pub enum Pass { ProbeBlend(Vec<ProbeJob>), View(ViewPlan), Post(PostInputs) }
pub struct SceneNeeds { pub store: SceneStore, pub samples: u32, pub glow: GlowTarget, pub velocity: bool }
pub trait Backend {
    fn prepare(&mut self, needs: &SceneNeeds) -> Prepared;   // pipelines, off the frame thread
    fn upload(&mut self, scene: &SceneData);                 // geometry, textures, materials
    fn execute(&mut self, frame: &FramePlan);                // one frame
}
```

Three rules come with it:

- **`Material` is lowered to exactly today's bytes.** One function in `mesh_render/` turns it into the
  slot word and table rows the shader reads now. The shader does not change in the step that adds it.
- **No per-title branch.** Two titles that run one program share a variant; a title's own numbers
  stay in its `Title` data ([ADR-0058](0058-per-title-behaviour-is-title-data-with-provenance.md)).
- **Pipeline keys come from the material, not the other way round.** The list of pipelines a scene
  needs is computed from its materials before the first frame, as today.

### 3. Materials in two tiers

- **Programmable tier:** wgpu today; Vita GXM or PS3 RSX are thinkable. Runs every row.
- **Fixed-function tier:** not one thing. The PSP's GU has one texture per pass and adds layers by
  drawing again. GX and PICA200 read several textures and combine them in stages. (Hardware facts
  from general knowledge, not measured by this project, so no score.) Where a program squares a
  texel (2048's), a fixed-function tier would need the texture squared ahead of time.

Each tier would lower the same `Material` its own way. No fallback is written until a backend needs it.

| Family | Mode numbers today | Becomes | GU | GX, PICA200 |
| --- | --- | --- | --- | --- |
| Picture or mask added, multiplied or cross-faded | 1, 2, 6, 7, 8, 9 (and pads 9.1 to 9.3), 12, 14, 18, 20, 24, 27, 28, 29, 31, 32, 33, 35, 39, 42, 43 | `AddPicture`, `MultiplyPicture`, `CrossFade`, `Pad`, `Gauge`, `LayerOpacity` | do most, one pass per layer; approximate 6 and 27 | do |
| PSP hull shine | 5 | a flag on the hull's extra pass | do: it is the PSP's own pass | do |
| Edge glow and simple mirror (30 and 34 also scroll) | 19, 23, 30, 34 | `Rim`, `MirrorMap` | approximate with an environment map | approximate, or a lighting table on PICA200 |
| Picture bent by another picture | 3, 11, 13, 36 | `Chevron`, `Lightning`, `DistortedOverlay`, `CrowdBustle` | drop the bend, keep the picture | do 13 and 36 on GX, approximate elsewhere |
| Lit per pixel through normal maps | 4, 15, 16, 21, 22, 37, 40, 41 | `Snow`, `PanelRoad`, `Crowd`, `Rock`, `GlassFresnel`, `PhongSpecular`, `ShipPaint` | approximate per vertex, drop the normal map | approximate |
| Reads the frame or runs noise | 10, 17, 25, 26 | `IceGlass`, `Water`, `Electricity` | drop the refraction and the noise; water is a scrolled blend | approximate 10 and 17, drop 25 and 26 |

38 is unused. The row's *rate* lane is a clock speed (0, 1, 1.875) that also carries codes: 2 the second
water family, 3 the damage lights, 4 Zone exempt, 8 and 9 reflection, 10 the hull overlay. These
become fields of `Material`.

**Weapon effects pick their look by role bits in the slot word, not by a mode number:** rim glow,
the bomb's, missile's and plasma's shells, the magstrip, ice, refraction, the light cone, the hologram.
They become `Surface` variants too (`mesh::slots` has the list). GU keeps the scrolled and blended
ones and drops refraction; GX and PICA200 approximate all.

**The glow mask.** Alpha of the scene target tells the bloom what glows
([glow-mask.md](../../rendering/glow-mask.md)). `Glow` is a constant, a texel channel or a program.
The PSP writes it through the stencil, so GU does the constant. Texel and program glow need an extra
pass or are dropped.

**Mods' shaders** are WGSL. Only the wgpu backend can run them; any other tier drops them.

### 4. The order, and what proves each step

Every step lands alone and leaves `main` working. **Proof for every step**, beside the gate:

- **Pixels:** `magick compare -metric AE` is 0 over a fixed set of stills, at least two ticks on each
  of Pulse, Pure, HD, 2048 and Omega, one in Zone, one split screen, and the same binary twice as the
  control. `final_state_hash` is equal.
- **Frame time:** `just bench-render`, interleaved old and new. **The machines that count are the
  Steam Deck and the Galaxy S24.** A desktop run only screens. The recipe runs on the machine it is
  called on, so the Deck runs the packaged game with the recipe's own switch, at 1280x800, 1920x1080
  and 3840x2160, old and new binary in turn:

  ```sh
  OAG_RENDER_BENCH_RACE=hd-new ./OpenAntiGrav.AppImage IMAGE --race --mode single_race --seed 1 \
    --autopilot --no-audio --size 1920x1080 --ticks 3000 --screenshot out.png
  ```

  The S24 runs the [in-game benchmark](../../tools/in-game-benchmark.md). The tie-breaker under load
  is `perf stat -e instructions:u`. A step that costs frame time is not merged.

| Step | What | Size | Own proof |
| --- | --- | --- | --- |
| 1a | Quick win: the 22 compares that skip the program mask go through it, and it grows from 32 to 64 codes | S (65) | No plain compare on a program is left in the shader; `scene` GPU time on the Deck and S24 |
| 1b | `oag-mesh`'s data half names no wgpu: `Blend`, `TexelFormat`, and a texture handle the uploader fills. The ratchet learns to hold one folder at zero | M (60) | `check-wgpu-reach`; load time equal |
| 2a | `Material` and its lowering, for the HD and Pulse loaders | L (50) | Every lowered vertex and row equals the old bytes, on every circuit and hull |
| 2b | The same for 2048 and Omega; the float constants become private to the lowering, and the race's seven files that look rows up by float get typed handles | L (45) | The same test; nothing outside names a `PROGRAM_` constant |
| 3 | `ViewPlan` without wgpu types: draws are ids, the recorder looks them up | M (45) | A test lists a view's draws with no device; `render_viewports` CPU equal |
| 4 | `oag-fx`: one description for the 14 pipelines (blend, topology, depth, textures, vertex layout) | L (45) | Stills with every effect on screen; pipelines alive equal |
| - | **Stop here.** Steps 5 to 8 wait for a named milestone | | |
| 5 | Frame targets and passes described as data | L (30) | Pass count and order per title equal |
| 6 | `oag-render` behind the interface (shadows, sun occlusion, probe blend) | L+ (30) | As above |
| 7 | Uploads and pipelines behind `Backend` | L+ (25) | Load time, pipelines compiled, cache hits equal |
| 8 | A second backend, with its own post chain | unknown | Its own ADR |

The order keeps the asked-for one (`oag-mesh`, then `oag-fx`, then `oag-render`) with one addition:
step 3 sits in `oag-raceplay` and comes before `oag-fx`, because the view's list is where an effect's
description has to land.

**`oag-post` is never moved.** It is 28 files of full-screen passes tied to each title's shader, and
a backend without programmable shaders would replace all of it. Its inputs (`Params`, exposure,
authored curves) are already plain values.

### 5. No console backend is planned

None is promised and none may be used to justify a step. Steps 1 to 4 stand on the gains above.

## Checked on paper against three cases

**A 2048 hull (mode 41 with probes).** `Surface::ShipPaint { reflect, exponent }` covers the row:
`tint.x` and `tint.y` today. `exponent: None` means the circuit's `Ship specular power`, so the
circuit's number is a per-view constant and not a material field. The probe map is
`Reflection::HullProbe`; *which* probe belongs to the craft, so it goes on the draw's instance. **What
the sketch got wrong first:** a compute pass fills the map before the race pass
(`crates/render/src/probe_blend.rs`), so a view has needs outside its own draw list. In steps 1 to 4
that stays a call in the recorder. In step 5 it is a pass in `FramePlan`. A fixed-function tier has
no compute and would read the nearest baked probe.

**HD's water with its planar reflection.** The mirror is a second `ViewPlan`: a mirrored camera, a
960x540 target and a filter that keeps the chunks marked for reflection. `Surface::Water` holds the
family, colours and scroll taps, one to several rows after lowering. **What does not fit a pure
list:** the reflected view doubles the sun and the prelit light, flips clip x to keep the winding, and
may use an oblique near plane. So `ViewPlan` needs per-view lighting and a projection, not just a
camera position. The water then reads "the reflection target": `Target` must be a name that one view
writes and another reads. Binding 15 serves both that and the behind-the-glass picture today, which
is the backend's business.

**The bloom hand-off.** The post chain picks the scene target's format and how colours are stored
(`SceneStore`), and every mesh pipeline is compiled for that format. So the flow runs backwards: from
post to mesh, before the first draw. The interface needs `SceneNeeds { store, samples, glow,
velocity }` as input to `prepare`, or pipelines are compiled twice. Alpha carries the glow mask, so
a target's description says what its alpha *means*. Order differs by title: Pulse composites after
the HUD, HD before. That stays `Title` data. The chain itself stays wgpu. **This is the case
that argues hardest against step 7:** format, store and override constants are one key today, and
splitting the key costs compiles.

## What must not be lost

| Today | How this keeps it |
| --- | --- |
| Override specialisation and the per-entry override table | Derived from materials; stays in `mesh_render/`. Step 1a makes it finer |
| Pipeline cache: one scope per build, early requests, worker compiles, the driver cache on disk | Untouched through step 4. `Backend::prepare` exists for it |
| Bindless textures and immediates on native | Behind the line; a draw names a material, not a bind group |
| The web build: 16 sampled textures a stage, 4 bind groups, no binding arrays | Only 1a touches the shader: the program tests and one override constant. No binding changes |
| wgpu types that may not leave the page's thread on the web | Better: after 1b a `Model` holds none on any target |
| One device for several windows ([ADR-0067](0067-a-multi-window-race-is-one-device-and-one-submission-per-window.md)), split-screen recording | Step 3 keeps "prepare, then record"; ids are per scene |

## Alternatives considered

**Wrap all of wgpu now.** Rejected. Most of 6,631 references move and the only gain is a backend
nobody has scheduled. Speed is *not* the reason: a toy loop of 2,894 commands (the total of
one headless HD run) cost about 3 to 4 us more through ids and a rebuilt list than direct calls, against 2,022 us to record and
submit a view. It leaves out cache misses in a real scene, so it shows the order of size and no more.

**Do nothing but keep the ratchet.** Honest and free. Rejected because the float modes get worse with
each material: 22 of them skip the mask today, and nothing noticed.

**Only step 1a.** Perhaps the one change here a player could measure. It is a good first lane whatever
is decided.

**A general material graph, or composable layers.** Rejected. Each program was recovered whole from
an original shader. An enum says which one; a graph would invite combinations no title has.

**Adopt another engine's layer.** Three public designs were read (documentation only).
[Bevy](https://docs.rs/bevy_pbr/0.18.1/src/bevy_pbr/material.rs.html) copies its scene into a render
world and prepares it there; a material is a trait that yields a wgpu bind group. The copy step
matches decision 1, the trait does not: it puts bind groups on the scene side.
[rend3](https://docs.rs/rend3) sits on wgpu with a render graph and separate routines; its repository
says it is in maintenance mode. [Fyrox](https://fyrox-book.github.io/rendering/server.html) has a
`GraphicsServer` trait over the graphics API, the shape of steps 5 to 8. Its book says the default is
the OpenGL server, because a small team cannot maintain several APIs. That is our position too.

## Consequences

**Good.** The four gains above. The line gets a definition that a script can check. A second backend
later starts from materials and view plans, and not from 42 floats.

**Bad.**

- Six lanes of work with no new picture.
- Formats and blends have two names, and one conversion to keep right.
- Most wgpu references remain after step 4. This is not "wgpu behind an interface", and nobody should
  read it as that.
- The enum is large, and adding a recovered program touches the enum, the lowering and the shader.
- A wgpu-free draw list is one step further from the GPU call when debugging.

**Risk.** Step 2's byte-for-byte test needs every circuit of five titles and will be slow; it must
join a test that already walks them. The race rewrites some rows every
frame (the pads, the Detonator's parts), so a material is not fixed at load: lowering has to hand back a
typed handle to the row.

## Open choices

1. **Accept as scoped, or stop earlier?** Decided 2026-12-17: 1a and 1b, then decide on 2a with
   their numbers in hand.
2. **Split `oag-mesh` into two crates after step 2?** Recommended: not yet. Holding the
   folder at zero in the ratchet is weaker (it counts names, and a method call on a wgpu value adds
   nothing) but costs no new crate. A split is the real guarantee if this one leaks.
3. **Is step 4 worth a lane?** Recommended: last, and only if a new effect is planned anyway.
