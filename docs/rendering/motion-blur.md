# Motion blur

> **Status, 2026-08-25: the tier this page chose is built.** The per-object
> velocity buffer, the `prev_mvp` uniform, the tile-max / neighbour-max /
> reconstruction chain and the always-on buffer are implemented as designed
> - `oag_post::motion_blur`, `mesh.wgsl`'s `velocity_of`,
> `mesh_render::Velocity` - under exactly the strength row and at the
> placement this page specified. It happened in the two steps the page
> sanctioned: camera reprojection shipped first as the stepping stone
> ([ADR-0028](../architecture/adr/0028-camera-motion-blur-first.md), plus
> [ADR-0029](../architecture/adr/0029-primer-capture-and-craft-focus-mask.md)'s
> live-feedback patches), and the velocity tier replaced it under the same
> row with no settings migration
> ([ADR-0030](../architecture/adr/0030-velocity-buffer-motion-blur.md) - the
> ADR this page said the tier owes). The predicted ghosting-on-rivals was
> observed live in the interim, which is as validated as a design prediction
> gets. What remains below as design rather than implementation: the
> airbrake flaps' own swing velocity, and this page's read on what the
> buffer deliberately does not solve.

**This is an invented feature, not a recovered one.** Wipeout Pulse has no
motion blur; nothing on this page came out of a disassembler, and nothing on it
carries a [confidence score](../reverse-engineering/confidence-rubric.md),
because a score would imply it was measured against the original. It belongs to
the [modern features](../overview/modern-features.md) track, alongside
ultrawide, HDR and FSR-class upscaling, and it is subject to the same rule those
are: a setting exists only when the thing behind it exists.

## What the originals have, per title (2026-10-08)

The sentence above, "Wipeout Pulse has no motion blur", was first written with no
capture behind it. What is known now, by title, with the evidence:

| Title | Original has a motion blur or speed blur? | Evidence |
| --- | --- | --- |
| HD/Fury (PS3) | **No.** No pass of its post chain samples a previous frame or a velocity, at rest, at 440 km/h or through a Turbo. The one boost-driven pass, `FunkLayerZoom`, draws a radial zoom-streak ring over the screen edge for about a second after a boost starts (and on damage); it is a pulse on an event, not a blur driven by speed or velocity. | Measured on RPCS3, full draw lists of complete frames with the live parameters read at the pause, four boots, plus the executable read: [funklayer-zoom.md](../ghidra/functions/ps3-hdfury-eu/funklayer-zoom.md). Confidence 85 (four boots with live reads). |
| Pulse PSP | None. Re-read at speed and in a boost 2026-10-21: the GE list ends HUD, bloom and nothing else. The one boost-driven smear is the HUD's own: every widget drawn `n` times at `alpha / n` for the 0.8 s of a speed pad's boost, which is not a screen pass and not a function of speed. | [hud-boost-smear.md](../ghidra/functions/psp-pulse-usa/hud-boost-smear.md), two GE lists of boost frames. |
| Pulse PS2, Pure, 2048 | Unread. | Open; tracked in `HANDOVER.md`'s thread index. |
| Omega (PS4) | Unread. Its settings registrar names a `MotionBlur` group beside Vignette and DepthOfField, so HD's answer does not carry over. | [lightmap-prelit.md](../ghidra/functions/ps4-omega-eu/lightmap-prelit.md) (strings only). |

So no measured original has the effect this page designs. The maintainer's rule
(2026-10-05) stands: the motion blur setting gains an `original` value only on a
title whose original has a recovered blur, offered only there, the way the shadow
setting's `original` tier is ([shadows.md](shadows.md)). None qualifies yet, so no
title is offered one.

The file and line references below were read against the tree at the time of
writing. They are there so an implementer can start from this page instead of
re-deriving the renderer's shape, and they will drift; treat them as
signposts, not as addresses.

## Why this is worth more than it looks

Two tiers were considered, and the cheap one is genuinely tempting.

**Camera reprojection** samples the depth buffer, reconstructs each pixel's
world position, reprojects it through the previous camera and blurs along the
resulting screen-space vector. It needs no change to any mesh pipeline, and on a
racing track it is not an approximation: the track ribbon, walls, scenery and
sky do not move, so reprojecting them as static geometry is *exact*. It costs
about two days.

**A per-object velocity buffer** writes the real screen-space motion of every
draw into a second render target, then runs the published tile-max /
neighbour-max / reconstruction chain over it. It costs about a week and a half.

The entire visible difference between them is the eight ships, and the failure
mode is counter-intuitive enough to be worth stating plainly:

> Camera reprojection does not fail to blur a rival. It **over**-blurs one.
> A rival holding station beside you barely moves on screen and should be sharp,
> but the camera has travelled a long way that tick, so reprojection computes a
> large velocity for it and streaks it.

In this game that is not a corner case. A race is largely spent alongside
someone.

The second reason is the one that decides it. [Modern
features](../overview/modern-features.md) keeps a table of what FSR 3.1 still
needs, and the same list appears in [the rendering
scope](README.md) and in
[ADR-0013](../architecture/adr/0013-anti-aliasing-architecture.md) as the reason
there is no `Taa` row. A velocity buffer moves two of its five rows:

| Prerequisite | Today | With this built |
| --- | --- | --- |
| Render resolution decoupled from presentation | Done | Done |
| A depth buffer the upscaler can consume | `StoreOp::Discard`, no `TEXTURE_BINDING` | **Done** - this needs both |
| Per-pixel motion vectors from every draw | Absent | **Done** - this is that buffer |
| Camera jitter, sub-pixel per frame | Absent | Absent, unchanged |
| A scene without UI in it | Absent | Partially - see below |

**That table is the argument as it stood when this was designed, and the last
row has moved since.** The UI-free scene is **Done** as of 2026-09-02, by
[ADR-0036](../architecture/adr/0036-ui-composites-at-presentation-resolution.md)
and [ADR-0038](../architecture/adr/0038-a-stage-with-no-scene-draws-at-presentation-resolution.md)
rather than by anything here - the scene now resolves into its own presentation
target and the UI composites over it afterwards, so the seam this design only
*demonstrated* is now exposed. Camera jitter followed on the same day
([ADR-0039](../architecture/adr/0039-camera-jitter-post-multiplies-onto-the-view-projection.md)),
and it is this design's `prev_mvp` that constrained where the offset could go:
the same phase has to reach the previous frame's matrix, or the jitter lands in
every motion vector this buffer writes.

That last row deserves precision rather than a tick. This design inserts its
chain *inside* `race::Scene::render`, before the HUD is drawn, so at that point
in the frame a UI-free scene demonstrably exists. What it does not do is hand
that scene downstream as a separate artifact, which is what FSR 3.1 actually
needs. The seam is shown to exist; it is not yet exposed.

Camera reprojection moves only the depth row, and its reconstructed velocity is
**not** a substitute for the motion-vector row: reprojection ghosts on exactly
the moving objects temporal reconstruction has the most trouble with.

Note also that [frame generation is deliberately out of
scope](../overview/modern-features.md), so nothing here should be justified by
it.

## Decisions, and why

**The velocity buffer is written on the frames that read it** (changed 2026-10-31, was
"always written"). The track and the hulls, where nearly every velocity fragment is, draw
with the write masked on a frame with no reader (`scene::velocity_gate::Readers`: the blur at
any strength, a temporal upscaler; a split with the blur on counts as a reader). The row
still live-applies (the gate is decided from the frame's own arguments, the buffer is cleared
every frame, so a reader never sees the last frame's), and a new reader is a new field in
`Readers`. The saving on AMD is 2 to 7 % of the HD race pass at 1280x800 and 1080p
([hd-gpu-cost](hd-gpu-cost.md)). The cost when read is still one `Rg16Float` write per fragment.

**The setting is strength, not technique.** `off | low | medium | high`, mapping
to a shutter fraction of the drawn frame's travel (a tick, in a capture) and to
a cap on the gather's taps (`MotionBlur::taps`, see "Fewer taps" below). Offering `camera` and `full` as user-facing
values would ship a value with no implementation behind it, which
`crates/display/src/display.rs` and ADR-0013 both refuse: *a row for infrastructure
that is not there is worse than no row*. It also means that if the cheap tier is
ever shipped first as a stepping stone, it can be replaced underneath the same
row without a settings migration.

**Blur length keys off the tick and the draw alpha together, not the tick
alone.** The simulation is fixed 60 Hz
([ADR-0007](../architecture/adr/0007-fixed-timestep-vs-original.md)). Until
2026-10-13 nothing drew between ticks, so above 60 fps consecutive frames
rendered *identical* state, and caching the previous transforms per frame
would have produced zero blur on a duplicate frame and full blur on the next:
an amplitude pulse that got worse the faster the machine was. So the cache was
promoted per tick, making the blur a constant 1/60 s of motion at any frame
rate.

The window now [draws between ticks](between-ticks.md): each frame has its own
draw alpha and its own poses. Kept per tick, every frame inside a tick would
measure a different fraction of a tick against one fixed previous pose, and
the blur length would pulse at the frame rate. So the snapshot is promoted
whenever the tick **or the draw alpha** changes (`MotionState`'s `FrameKey`):

- In the window every frame promotes, the velocity is the travel across the
  real frame delta, and the shutter is a fraction of that, as a camera's
  would be. At 240 Hz the smear is a quarter of what it was at 60.
- A frame drawn at a tick exactly - every capture, a paused race, the warmup -
  has alpha `1.0`, so for those the key is the tick alone and they promote
  per tick as before, drawing exactly what they drew. A paused race keeps the
  smear of its last promotion, as it did.

**The chain runs after bloom, inside `Scene::render`.** Both halves of that are
load-bearing and both look wrong at a glance:

- *Inside `Scene::render`, not `Framebuffer::resolve_scene`.* This was written
  when the HUD and the perf overlay were drawn into the same target immediately
  after the scene, so a pass sitting alongside FXAA and SMAA in
  `oag_present::upscale` would have smeared them. Since
  [ADR-0036](../architecture/adr/0036-ui-composites-at-presentation-resolution.md)
  neither is in that target - both composite at presentation resolution - so
  the smearing argument no longer holds. The placement stands on the *other*
  reason it always had: the blur wants the scene's own depth and velocity
  attachments, which exist inside `Scene::render` and nowhere downstream of it.
- *After bloom, not before.* Physically, motion blur belongs before bloom.
  Here it must not: alpha is bloom's glow mask, stamped by the track ribbon and
  the exhaust flare, and blurring alpha corrupts the mask. The clear at the top
  of the race pass is `a: 0.0` for exactly this reason. Bloom composites
  additively into the scene view and the blur then reads the composited result.

**Neither extra attachment is resolved under MSAA.** With `msaa4x` the depth and
velocity textures are `sample_count: 4`; both are read with `textureLoad` at
sample 0. Averaging velocity across a silhouette edge produces a vector that
describes neither surface, and reading sample 0 sidesteps the question of
whether `Rg16Float` is resolvable at all. One decision covers both attachments.

**The reconstruction filter is written from the published description**, not
transliterated - McGuire et al., *A Reconstruction Filter for Plausible Motion
Blur* (I3D 2012). This is the rule
[ADR-0012](../architecture/adr/0012-wgsl-upscalers-not-native-fidelityfx.md)
sets and the way FXAA was already done.

## Implementation sketch

**Attachments**, in `oag_raceplay`. ~~The depth texture gains
`TEXTURE_BINDING` and the pass's `depth_ops.store` becomes `StoreOp::Store`~~ -
**done**, by the camera tier, which reads that depth every frame. Add
an `Rg16Float` velocity target at the scene's sample count, `RENDER_ATTACHMENT |
TEXTURE_BINDING`, resized alongside depth, cleared to zero each frame with no
`resolve_target`. The race pass gains a second colour attachment.

**Shader**, in `oag_mesh::mesh_render` and `mesh.wgsl`. `Uniforms` gains one
premultiplied `prev_mvp`; `VertexOutput` gains current and previous clip
position; add a second fragment entry point returning `@location(0)` colour and
`@location(1)` velocity as the NDC delta, halved and y-flipped into UV space.

> `prev_mvp` is deliberately **not** symmetric with the existing
> `view_projection` / `model` pair. Those are separate because fog and lighting
> need world position; velocity needs only clip position. Say so in the doc
> comment, or the next reader restores the symmetry and adds 64 bytes to every
> draw for nothing.

**Pipelines.** `mesh_render::build` gains a `Velocity::None | Velocity::Write`
argument - an enum rather than a `bool`, matching how `Depth::Scene` /
`Depth::Sky` already reads in the same function. Two of its three callers want
it off - the asset viewer's `crates/view/src/orbit.rs` and
`crates/render/tests/msaa_resolve.rs`; only `oag_raceplay` wants it on - and a
missing velocity write is invisible in the final image, so the call sites need
to say which they mean rather than passing a bare `false`.

**Previous transforms.** `Scene` caches the previous drawn frame's
view-projection and per-ship model matrices, promoted when the motion tick or
the draw alpha changes (see "Blur length" above).
`Scene::render` takes `&self`, but the struct already holds its exhaust and
spark pipelines in a `RefCell`, so this needs no signature change. Static
geometry keeps passing identity; the sky passes the previous frame's camera
translation, which cancels against that frame's view-projection and leaves it
with rotation-only velocity.

**Post chain**, as `oag_post::motion_blur`, following the shape every
other pass in that module already has: `new(device, format) -> Result<Self>`,
targets built lazily at the first `render` because that is the first time a size
is known, `output()`, uniforms written only when they change. Four passes -
tile-max, neighbour-max, reconstruction, and a blit back into the scene view
(the pass cannot read and write one texture, and `Scene::render` holds only a
`TextureView`, so this is a blit rather than a copy). Build it lazily and treat
a build failure the way bloom does: report once, carry on. A race without motion
blur is a sharper race, not a broken one.

> **Weight the taps by depth.** Without it the background drags across
> foreground silhouettes, which is the single difference between an effect that
> reads as motion blur and one that reads as a bug.

> As built the chain is **six passes and five targets**, not four:
> `prepare` folds velocity and depth together so the rest of the chain reads
> one binding whatever the scene's sample count, and tile-max runs separably,
> one axis at a time.
> [ADR-0030](../architecture/adr/0030-velocity-buffer-motion-blur.md) counts
> five and four, which is what landed with it; the separable split came
> after. ADRs are immutable, so this line and
> `oag_post::motion_blur`'s module docs carry the current count.
>
> The warning above was earned twice. The first tier had no per-object
> velocity at all, which is the whole of ADR-0028 and ADR-0029. The second
> got the depth weighting right and then lost half of it in the *velocity*
> weighting: the gather's third term - the paper's product of two cylinders,
> which credits two surfaces for sharing a motion - was written against the
> tile neighbourhood's dominant reach instead of the centre pixel's own. That
> reach is `>= own_reach` by construction, so the substitution could only add
> weight, and the term is the one with no depth gate: a **still** surface in
> front of a fast one took a full-weight tap of whatever was behind it,
> measuring 199 of 255 at a test block's silhouette. Fixed to
> `min(tap_reach, own_reach)`, pinned by
> `a_still_surface_over_a_moving_background_keeps_its_colour`.

### Cost, measured

The number ADR-0030 says belongs here once measured on real hardware. Intel
Arc (ARL) integrated graphics, 1920x1080, `strength 0.5`, the whole chain
timed over 50 submissions:

| | ms/frame |
| --- | --- |
| Square tile-max, as ADR-0030 landed | 2.6 |
| Separable tile-max | **1.2** |
| Separable, with the reduction stubbed out entirely | 1.1 |

The square form was not doing more arithmetic - both forms touch every pixel
once - it was doing it in `ceil(w / tile) * ceil(h / tile)` fragments, which
at 1080p is 299 threads each running 7,569 serial `textureLoad`s. Splitting
the reduction into a horizontal pass at `ceil(w / tile)` by `h` and a
vertical one onto the tile grid puts the first pass's work in 24,840
fragments instead, and what remains of tile-max is now within noise of free
at 1080p on that adapter. It is not at 4K: on a Raphael iGPU the horizontal pass alone
cost 5.6 ms there, because its loop's runtime trip count kept every load serial. Unrolled
sixteen wide it costs 1.7 ms (0.7 ms on a Steam Deck), with an identical tile grid; see
[the half-gather blur rung](motion-blur-half-rung.md).
This is worth knowing generally: **the reach cap doubles as the tile size, so
a generous cap makes the tiles large**, and a square reduction over a large
tile is the one shape where a fullscreen pass can starve the GPU.

#### The extent, not the allocation

Reported from play on a **Steam Deck**, 2026-09-04, with dynamic resolution
on and `motion_blur = high`: the overlay's `BLUR` row read **4-5 ms**, in the
same ballpark as the FSR 3.1 chain beside it. That is the first reading of
this chain on the first-tier target, and it is not the same machine or the
same resolution as the table above.

Part of it was work on pixels nobody sees. Since
[ADR-0037](../architecture/adr/0037-dynamic-resolution-varies-a-viewport-not-an-allocation.md)
the scene target is allocated at the render-scale ceiling and the controller
draws into a *sub-rectangle* of it, and every pass here was a fullscreen
triangle over the whole target - so the chain paid the ceiling's price at
every extent. It was invisible in the picture, which is why it survived:
`fs_reconstruct` already returned the centre tap unchanged outside the
rectangle and `fs_copy` samples a texel centre exactly, so the two rasters
produce byte-identical scenes. Each pass now sets a viewport - the tile
reductions onto the tile grid their own rectangle reduces to - and what is
left outside is the clear alone.

Two consequences worth carrying:

- **`drs::Cost` counts this chain as `scalable`**, "what falls when the
  render extent does". Until the raster fell with the extent, that was a
  claim the code did not honour, and a controller that lowers the resolution
  chasing a cost that will not move is
  [ADR-0042](../architecture/adr/0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md)'s
  own failure mode.
- **A load operation has no sub-rectangle.** The four intermediates a later
  pass reads outside its own rectangle are still cleared whole, which is what
  keeps them zero rather than stale; the copy pass onto the caller's scene
  must *not* clear, and clearing it wiped everything outside the rectangle the
  moment the raster stopped covering it.

A second consequence of the same asymmetry, found beside it: **the tile edge
is `MAX_STRETCH` of the extent, so it moves on every controller step**, and
`resize` rebuilt all five scratch targets whenever it did - two of them
allocation-sized, for a reason that has nothing to do with either. Only the
three tile targets depend on the edge now, and
`a_moving_tile_edge_does_not_reallocate_the_full_size_targets` pins that. The
seven bind groups are still rebuilt on a step, which is the shape the
`Groups` cache exists to keep off the *per-frame* path and is left there.

The rest is the gather itself: up to 15 taps, two fetches each, on a frame
where nearly everything moves - the `dominant_len <= 0.5` early-out that
carries a still scene almost never fires in a race. Measured 2026-10-03 on HD
on an integrated GPU (Ryzen 7900's Raphael, `OAG_RENDER_GPU_BENCH` with
`--autopilot`, `high`), the gather was 14.6 of the chain's 15.9 ms at
1600x900 and the chain 59 ms at 3200x1800, the reach cap being a fraction of
the extent so the same taps stride four times the texels. Two changes, both
picture changes judged from the captures:

- **The tap count follows the smear.** One tap per 4 px of the
  neighbourhood's reach, odd, between 5 and 15 (`TAP_SPACING_PX`,
  `MIN_TAPS`): a short smear sampled fifteen times re-read the same texels.
  The chain 15.4 -> 11.1 ms at 1600x900, 59.3 -> 49.9 at 3200x1800, for a
  mean change of 0.7/255 over the frame.
- **BLUR RESOLUTION `half`** (`display::BlurResolution`, per render profile,
  `full` by default) gathers at half size each way and blends the smear back
  over the full-size frame - premultiplied by the share of the result the
  taps rather than the centre contributed, and upsampled by depth as well as
  distance so a still edge keeps its own side. The chain 4.6 ms at 1600x900
  and 19.3 at 3200x1800. The smear reads grainier, which the maintainer
  judged too much to make it the default: it is the setting for hardware
  that needs it. Two shapes failed on the way and are pinned by the tests: a
  *difference* from the half-size centre left a two-pixel block unsmeared
  (`the_half_resolution_gather_smears_a_two_pixel_block`), and a plain
  bilinear upsample bled the background across a still silhouette, 201 of
  255 (`a_still_surface_over_a_moving_background_keeps_its_colour`, now run
  at both resolutions).

**The setting** follows `AntiAliasing` exactly, because it is the fullest
worked example in the tree: an enum in `oag_display::display` with `name()`,
`ALL`, `FromStr`, `Display` and the `TryFrom<String>` / `Into<String>` serde
pair; a field on `Graphics`; a tuple in `menu_seeds`; a `kind = "choice"` row in
`assets/ui/menu.toml` whose `values` are exactly `ALL`, in order; an arm in
`Session::apply_setting`; a per-frame argument on `Scene::render` next to
`anim_seconds`; and a field on `race::CaptureOptions` so `--screenshot`
reflects it, the way `bloom` and `msaa` already do.

> All of that exists now (`display::MotionBlur`), the `CaptureOptions` field
> included: `race::capture` holds the last tick back, renders a discarded
> **primer** frame at the tick-before-last camera, then the real one - so a
> `--screenshot --motion-blur medium` shows the same smear a player sees,
> and the tier comparison this page wants has its tool. `--motion-blur`
> overrides the settings file for one run, like `--anti-aliasing`. See
> [ADR-0029](../architecture/adr/0029-primer-capture-and-craft-focus-mask.md),
> which also records the shipped tier's **craft focus mask**: the first
> real-race session confirmed this page's prediction that camera
> reprojection smears the craft (the player's own included), and the cheap
> counter is to project every drawn craft's bounding sphere and have the
> gather skip those pixels, depth-tested so the road still blurs up to each
> silhouette. The velocity tier replaces the mask with measurement.

### The tile lattice, and the jitter that hides it

Reported from play, 2026-08-31: with motion blur on, steering through a turn
shows faint **squares near the centre of the screen**. They are the tile grid.

Every pixel of a tile reads the same dominant velocity, so wherever the
scene's motion ramps across the screen - the road ahead of a craft, most of
the frame in a turn - the gather's span changes in steps rather than
smoothly. The reach cap doubles as the tile edge, so those steps are `8 %` of
the viewport height apart: **87 px at 1080p**, and the lattice is anchored to
the window rather than to the world, so the scene flows through a stationary
grid. That is what makes a small error legible - the eye locks onto
stationary structure in a moving field.

Measured by driving `post::motion_blur`'s own chain on a synthetic frame:
velocity purely vertical, its magnitude ramping along x from zero to past the
cap, depth flat, and the colour a 40-row bright block, so the smear above the
block reads the gather out directly. At 1920x1080:

| | peak phase of the profile's \|2nd difference\|, mod 87 | ratio over median |
| --- | --- | --- |
| Nearest tile lookup, `strength 0.5` | **0** - the tile edge | 2.33 |
| Nearest tile lookup, `strength 0.75` | **0** | 2.59 |
| Jittered lookup, `strength 0.5` | 84 | 1.48 |
| Jittered lookup, `strength 0.75` | 84 | 1.43 |

Before the jitter, every tile boundary from x=174 to x=1305 stepped the smear
profile up by 0.9-2.4 levels in a single pixel column - 5-13 % of its own
level, 3 to 10 times the local trend, and **always the same sign**, which is
neighbour-max raising the dominant as the lookup crosses over. After, the
mean tile-edge step is 0.8 times the local trend with mixed signs: gone.
A control period of 44 px shows no phase preference either way (1.29-1.35),
which is what says the 87 px result was the lattice and not the measure.

Confirmed in play the same day: the squares are gone, and what is left is a
faint dither along a smear's edge that is not visible in motion, only on a
frozen frame. That is the trade landing exactly where the comment says it
would.

Two things the measurement does *not* say. The steps vanish at both ends of the ramp -
below half a pixel of dominant motion the pass returns the pixel untouched,
and past the cap every tile clamps to the same value - so the blocking only
lives in the band between, which is why it reads as local rather than as a
full-screen grid. And it was never reproduced in a capture of a real race:
at the ~85 km/h a headless `--race --hold cross` reaches, the whole effect is
0.6 of 255 and the lattice does not rise above the scene's own content.

The trade the jitter makes is in
[`motion_blur.wgsl`](../../crates/post/shaders/motion_blur.wesl)'s own
comment: a smear's boundary becomes stochastic where it was hard. It cannot
under-reach - the tile the lookup lands on is at most one away, and that
tile's neighbour-max already covers the pixel's own tile.

**The other two suspects, ruled out rather than assumed.** The centre tap's
`TAPS / max(own_reach, 0.5)` weight follows the smooth per-pixel reach, so it
can bend the ramp but cannot step it. And `SOFT_Z` compares nonlinear 0..1
depths against a constant, which *is* dimensionally wrong - the world
distance it tolerates grows with the square of the distance - but it
contributes nothing here: the same velocity ramp run against a flat depth and
against a perspective road (z 4..3000, near 0.1, far 5000) gives profiles
that differ by 3 levels out of 198, and a constant velocity over that road
depth gives no structure at all. Worth fixing on its own terms; not worth
blaming for this.

### Grain, and what replaced the tile wobble (2026-10-05)

Reported from play: "the motion blur feels quite grainy and not smooth".
Measured, not assumed; all of it *chosen, not measured off the original*, as
the effect is this project's own.

**Cause.** Two per-pixel `sin`-hash noises, both spatially white, both a pure
function of the pixel (no frame index), so the pattern is *static in screen
space* while the scene moves under it. (1) the +/-half-tile wobble of the tile
lookup that hid the lattice above: neighbouring pixels landed on different
tiles, so they gathered along different spans, which is noise in the *value*
of the smear and not only in where the taps fall; (2) the tap-offset dither.

**Method.** Pulse, `--race --autopilot --motion-blur high --size 1280x720
--ticks 400` and 401, headless. Reference: the same frame with wobble and
dither off and 63 taps at 1 px spacing. Metric: RMS of the 5x5 high-passed
difference (variant minus reference), over the pixels blur visibly changed
(55,693 of them, HUD rows excluded), plus the frame-to-frame correlation of
that residual between ticks 400 and 401.

| variant | hp-RMS vs reference (0-255) | frame-to-frame corr |
| --- | --- | --- |
| as shipped (wobble + dither, 15 taps) | **4.12** | 0.28 |
| wobble off | 3.24 | 0.08 |
| dither off | 3.96 | 0.23 |
| both off (15 taps, 4 px) | 2.98 | -0.09 |
| **bilinear tile lookup, dither kept** | **3.44** | 0.13 |
| bilinear tile lookup, dither off | 3.08 | 0.06 |
| half-resolution gather | 4.81 | 0.21 |

Attribution, in quadrature over the 2.98 floor (the 15-tap sampling itself):
the wobble is about 2.6, the dither about 1.3, so **the wobble was roughly
80 % of the grain energy in a real frame**. Half resolution adds about 0.7
on top of full. Raising the cap to 63 taps changes nothing here, because the
tap count follows the reach (`TAP_SPACING_PX`) and the cap is not what limits
it at 1280x720.

**What landed: a bilinear tile lookup.** The gather reads the neighbour-max
of the four nearest tile centres and interpolates, so the span is a continuous
function of the pixel: no lattice and no per-pixel noise. Pulse 1280x720,
4.12 -> 3.44 hp-RMS (77 % of the way to wobble-off's 3.24; the
remainder is the dither and the smoother span itself differing from the
nearest-lookup reference), and HD shows the same on the right-hand wall.
GPU cost, `OAG_RENDER_GPU_BENCH=150` at 1600x900 on a discrete GPU, `high`:
the chain 441 -> 427 us (four tile loads in place of two hashes and one; no
measurable cost). The synthetic ramp of the section above is now a test,
`lattice_tests::the_tile_lookup_leaves_neither_a_lattice_nor_grain_on_a_ramp`:
peak/median of the per-phase mean `|2nd difference|`, 1.62 / 1.58 at
`strength` 0.5 / 0.75 (the hash wobble measured 1.68 / 1.47; a nearest lookup
1.98 at phase 86, the tile edge, and the test fails there). Cap interpretation:
at a hard edge of a fast object the blended span now ramps over a tile width
where the nearest lookup stepped; the two neighbour-max tiles still bound it.
Opposing velocities in adjacent tiles cancel in the lerp; not seen in a
race frame, noted.

**Tried, and not worth it.** Interleaved gradient noise for the dither in
place of the `sin` hash: 3.48 vs 3.44, no change in hp-RMS or in a 3x3
low-passed residual (0.96-1.04 across hash, half amplitude and a 4x4 Bayer).
Halving the dither amplitude: 3.20, but it trades grain for banding at a
hard edge (the dither-off synthetic ramp: grain 0.08 but 2.18x peak/median
from tap staircase, against 6.1 grain with dither on). Tap spacing 3 px
(21 taps): 3.16 for roughly 1.4x the gather.

**What is left, and why it is not landed.** The dither is the remaining
grain (about 1.3 of the 3.44) and on the synthetic block-on-black ramp it is
the whole of it (mean 6 levels per pixel against 0.08 without). It can only
be removed by more taps (cost), a temporal resolve (the FSR 3 history could
accumulate it; the dither would need a frame index in the uniform) or a
post-filter on the blurred region. Ranked by quality over cost: temporal
accumulation of an animated dither > tap spacing 3 px > a depth-aware 3x3
filter on the blurred region only > full-res gather as the default. See the
handover thread `motion-blur-grain`.

## What the velocity buffer does not solve

Both of these read as solved once an MRT target exists. Neither is.

**Airbrake flaps.** `Drawable::deflect_airbrakes` builds a rigid transform from
the flap angle and applies it to the model's rest vertices on the CPU, so the
flaps move in *model* space, before the ship's own matrix, and a per-draw
`prev_model` knows nothing about them. The good news is that because the
deformation is a rigid transform, the previous flap position is analytically
recoverable from the previous angle - two `f32` per ship, not a duplicated
vertex buffer. The awkward part is that the flaps are a vertex sub-range inside
the ship's single draw, so they need two extra draws carrying their own
`prev_vp * model * prev_swing`.

**Additive particles.** The exhaust flare, its trail and the collision sparks
are camera-facing quads rebuilt from scratch every draw, with no frame-to-frame
vertex correspondence at all - the recovered behaviour is explicit that [there
is no history buffer
here](../ghidra/functions/psp-pulse-usa/exhaust.md). There is no previous
position to compute a velocity from, and no amount of MRT invents one. Give both
pipelines the second target with an empty write mask so those pixels keep the
velocity of whatever is behind them.

Be honest in the code comment about what that actually does, because it is not
the same as excluding them. Those pipelines are depth-write-off, so both the
velocity *and* the depth at a particle pixel belong to the surface behind it.
Reconstruction will therefore blur the particle along the background's velocity
while the depth weighting treats it as foreground - the very artifact that
weighting exists to prevent. This is accepted rather than fixed: the geometry is
additive, low contrast and already bloomed, so it should be imperceptible. It is
listed below as a thing to check, not to assume.

**Camera cuts.** A view switch or a respawn moves the camera further in one
tick than any surface really travelled, and every pixel measures that jump.
The reach cap bounds it to one frame of at most [`MAX_STRETCH`] of the
viewport height, which is why nothing has had to be wired yet - but nothing
*is* wired, and the pass no longer holds the state a reset would clear.
[ADR-0028](../architecture/adr/0028-camera-motion-blur-first.md) left a
`MotionBlur::reset` for whoever wired those events; the velocity tier is
stateless across frames, so that method is gone and the cache to invalidate
is `race::scene::frame::MotionState` instead. Whoever wires a cut clears the
snapshot there, and the frame after it measures zero.

**The impact shake (solved 2026-10-01).** The shake turns the view by up to six
degrees in one tick, and a velocity buffer built from the shaken views reads
that as the world flying past: the first frame of a hard hit smeared whole,
which the original does not (seen against PPSSPP, 2026-09-30). **The velocity
buffer stays true screen motion**, because the temporal upscaler reprojects its
history with the same attachment and that history has to follow the shake; it
is the blur's prepare pass that takes the shake out. A rotation about the eye
moves a pixel by an amount that depends on where it is on screen and not on how
deep it is, so one clip-space matrix describes the whole frame:
`projection * previous * current^-1 * projection^-1`, with `current` and
`previous` the view-space shake rotations of this and the last tick
(`Race::view_shake_rotation`; the previous one rides in `MotionState`'s
snapshot). It reaches the pass as `motion_blur::Frame::lens_motion` and
`fs_prepare` subtracts the pixel's own shake motion from the velocity it reads;
identity, with no shake in either tick, subtracts exactly nothing. A first
attempt that built the velocity from the unshaken camera instead was dropped
because it also removed the shake from what the upscaler sees, for the whole
0.6 s decay. Since 2026-10-18 the same map also carries the field of view's
change, below, and is built by `Race::lens_screen_motion`.

Evidence: `--force-shake 120:1.0 --ticks 121` on the grid, a still craft, so
the blur has nothing to blur and a frame with it on must equal the frame with
it off. Before, the two differ by RMSE 0.07 (the whole frame smeared); after,
byte-identical, at 480x272 and 1440x816, severity 0.3 and 1.0, ticks 120 to
134. Pinned by `crates/game/tests/shake_blur_ground_truth.rs` (disc-backed,
fails if `Scene::render` drops the map), `the_blur_is_given_the_shakes_own_screen_motion`
(the matrices, from a cold shake and mid-decay) and `post::motion_blur::shake_tests`
(the shader, on a device).

**The field of view (solved 2026-10-18). Chosen, not measured**: the originals
have no motion blur. Reported from play on Pulse PS2 and HD with Piranha: on a
speed boost, a smear of the craft's own red and yellow trailed behind it. The
cause is the boost's field-of-view kick (`[graphics] boost_fov_kick`, this
project's own effect). On a pad it opens at `BOOST_FOV_OPEN_RATE`, widening the
projection's tangent by `0.15 * gain` in the first tick - 4.8 % at the
strongest tier, 32, which the reporting player runs - and the velocity buffer
read that zoom as everything rushing toward the middle of the screen. The
player's own craft is the one thing under the chase camera that otherwise
holds still, and its wings sit nearest the screen's lower corners, where a zoom
moves a pixel furthest, so its hull smeared back over the track for the first
three or four ticks of every boost. Every craft smears the same; Piranha shows
it most because its swept wings reach further toward the corners and its
saturated red and yellow stand out against the cool track. Feisar under the same
capture (HD, its own pad plus four ticks) smears its dark grey wings by the same
mechanism and reads far less.

A change of field moves a pixel by its screen position and not its depth, the
same property the shake has, so the shake's map was generalised rather than a
second mechanism added: `previous_projection * previous_shake * shake^-1 *
projection^-1`, with the unjittered projection kept in `MotionState`'s
snapshot beside the shake (and copied across a cut with it). It is exactly the
identity when neither tick shook and the projection did not change. The
velocity buffer stays true screen motion for the temporal upscaler, as it does
for the shake. It also takes out the original's own speed widen
(`SPEED_FOV_GAIN_DEG`, about 2 degrees across a pad) and a change of the
player's fov setting mid-race. The trade, chosen: the radial streak a widening
field would draw over the track is gone with it, since the prepare pass cannot
tell craft pixels from world pixels; the track keeps the blur of the camera's
real travel.

Evidence, `--race --team piranha --class flash --autopilot --size 1280x720
--motion-blur high` (and `off`) against the reporting player's settings
(`camera_view = "far"`, `msaa = "4x"`), the craft reaching its first pad
between ticks 553 and 556 on both Pulse PS2 (`pulse-ps2-eu.chd`) and HD
(`hdfury-ps3-eu-dec.iso`); "before" is the same tree with the map built from
the current projection twice, which is what the shake-only map was.
Mean `|high - off|` over the hull, 0-255 per channel, inside the `off` frame's
red-and-yellow mask eroded by 2 px:

| Title, `boost_fov_kick` | tick 553 | 556 | 559 | 562 |
| --- | --- | --- | --- | --- |
| PS2, 32, before | 0.00 | **14.29** | 3.22 | 0.03 |
| PS2, 32, after | 0.00 | 0.00 | 0.00 | 0.00 |
| PS2, 16 (the default), before | 0.00 | **6.52** | 0.18 | 0.00 |
| PS2, 16, after | 0.00 | 0.00 | 0.00 | 0.00 |
| PS2, 0 | 0.00 | 0.00 | 0.00 | 0.00 |
| HD, 32, before | 0.54 | **2.41** | 1.32 | 0.59 |
| HD, 32, after | 0.54 | 0.21 | 0.34 | 0.53 |
| HD, 16, before | 0.54 | **1.53** | 0.84 | 0.31 |
| HD, 16, after | 0.54 | 0.23 | 0.34 | 0.34 |
| HD, 0 | 0.54 | 0.22 | 0.31 | 0.23 |

After the change both titles read as the kick-off row does. HD's interior mean
is small because its hull's mask is a third of the size and the smear sits at
the wing edges; the crops show the wings dragged downward and outward before
and sharp after, at the size a player sees them. The track and the speed pad
under the craft keep their smear.

Pinned by `crates/game/tests/shake_blur_ground_truth.rs`: `--force-boost-kick
120:1.0 --ticks 121` opens the kick on a still craft on the grid (16 % of the
tangent in one tick at the default tier) and the frame must be byte-identical
with the blur on and off. Before the change the blurred frame smeared whole.
`the_blur_is_given_the_boost_kicks_own_screen_motion` pins the matrix at three
depths and fails for a map built from the current projection twice.

[`MAX_STRETCH`]: ../../crates/post/src/motion_blur.rs

## Settle these before writing any shader

**Is `Rg16Float` multisample-renderable at 4x here?** Reading sample 0 avoids
the question of *resolvability*, but not whether the format can be a
multisampled attachment at all. Probe
`adapter.get_texture_format_features(Rg16Float)` for `MULTISAMPLE_X4` first.
This project already has a monument to assuming otherwise:
`crates/render/tests/msaa_resolve.rs` pins why there is no `Msaa2x` row,
`sample_count: 2` having failed device validation on every adapter here rather
than only some. Note that it is a live tripwire, not a historical record - it
also pins the condition under which 2x could come back, and asserts that if
*that* check ever fails, `Msaa4x` needs the same treatment. Read it before
adding a format assumption of your own. Multisampled `Rg16Float` is far more
ordinary than sample-count-2, so the probe will very likely pass - but
discovering otherwise after the shader is written is expensive. Fallbacks: `Rgba16Float`, universally
multisample-renderable at four more bytes per pixel; or gate the combination
with a `warn_when` on the menu row, for which the reconstruction row's existing
warning against the upscaler is exact precedent.

**Does bloom render correctly today?** This design inherits bloom's placement
and its colour-space handling, and "bloom works, copy it" is weaker evidence
than it sounds: the flat `[graphics] bloom` key of that time defaulted off and had no
menu row, so it was not exercised by anyone playing normally (today's row is the per-title
`graphics.bloom`, [bloom-setting.md](bloom-setting.md)). Its pipelines are built with the sRGB
suffix removed while the view it writes is the framebuffer's sRGB view. Set it
on, take one screenshot, confirm it before the blit-back inherits the same
arrangement.

**Is the particle artifact above actually imperceptible?** Capture a boost plume
against fast-moving track and look specifically for the plume smearing along the
wrong axis. If it shows, suppressing blur where velocity and depth disagree is
the fix, and it is not budgeted below.

## Cost

About a week and a half.

| Days | Work |
| --- | --- |
| 1-2 | Attachments, `Uniforms`, the second entry point, the `build` argument, three callers |
| 3 | Previous transforms, airbrake flaps, particle write masks |
| 4-6 | Tile-max, neighbour-max, reconstruction, blit-back |
| 7 | The setting, the menu row, the settings and menu test pins |
| 7.5 | The velocity readback test - it needs a headless wgpu harness, though `msaa_resolve.rs` gives the pattern |
| 8-9 | ADR-0024, these docs, the gate, screenshot verification |

**The shader is not the long pole.** The velocity target touching every pipeline
that draws into the race pass is, and so is this repository's own overhead: an
ADR, and four tests that will fail until the option is wired end to end.

Those tests, so they are not a surprise:

- The settings pages' rows must equal their type's `ALL`, as an ordered
  sequence.
- Every setting-bearing row must appear in `menu_seeds`, and every seed must
  name a key the settings file actually has. Together these catch a half-wired
  option, which is their whole purpose.
- The `UNIFORMS_SIZE` pin in `oag_raceplay` fails the moment `Uniforms`
  grows. That is intended: it is what makes the two mirrored definitions stay
  mirrored.

Worth adding a fifth: draw one moving quad, read the velocity target back and
assert the sign and rough magnitude. A y-flip in the velocity encoding is the
most likely single bug and it is invisible in the final image.

## The owed ADRs are written

This section used to say "ADR-0024 is owed" (four ADRs landed in between).
Three now exist:
[ADR-0028](../architecture/adr/0028-camera-motion-blur-first.md) for the
stepping-stone camera tier,
[ADR-0029](../architecture/adr/0029-primer-capture-and-craft-focus-mask.md)
for the primer capture and the interim focus mask, and
[ADR-0030](../architecture/adr/0030-velocity-buffer-motion-blur.md) for this
page's own tier - the always-on buffer, the sample-0 MSAA reads, the settled
`Rg16Float` question (multisample-renderable at 4x, pinned by a live test
with `Rgba16Float` as the fallback), and both unsolved cases above.

## Ghosting: measured, not reproduced (2026-10-05)

The maintainer reported the bilinear tile lookup ("Grain, and what replaced the
tile wobble") sometimes reads as ghosting. `motion_blur/ghost_tests.rs` builds
scenes whose swept path is known (a still block over a fast background,
opposing movers, perpendicular movers) and measures the energy the chain puts
outside that path: 0.0003, 0.0000 and 0.0000 of the scene's energy.

Those numbers are identical on the pre-grain shader (`bd229d257^`), because
every region has one uniform velocity and the tile lookup then returns the same
value either way. So the scenes guard against off-path leakage but do not
isolate the lookup; the ghosting the maintainer sees needs a velocity
*gradient* scene, not yet built. The line profile also shows gaps inside the
swept band at v=0.1 (discrete tap copies) on both shaders - a tap-count
effect, not the grain change.

Tests that allocate frames: `lattice_tests::frames` once shadowed its `count`
parameter with a byte count and rendered 8 million frames (51 GB resident);
run new `oag-post` tests under `systemd-run ... -p MemoryMax=8G`.

## What an alpha-blended effect writes to velocity, 2026-10-10

A blended pass writes no depth, so by default its velocity target is masked
empty and the pixel keeps the velocity of the surface behind it. For an effect
attached to a craft that is wrong on a hard turn under a chase camera: the
track behind has a large screen motion, the craft has almost none, and the blur
drags the glow along with the track (a ghost beside the flame). **Chosen, not
measured**: the originals have no motion blur, so there is nothing to compare
against. Repro: `oag-game data/images/hdfury-ps3-eu.iso --race --team feisar_c1
--no-audio --screenshot out.png --ticks 300 --input-script
verification/scenarios/hd-airbrake-left.inputs --motion-blur high` (add
`--pose-boost 0.4` for the plume), against `--motion-blur off`. Crops kept in
`data/reference/motion-blur/fx-ghosting/`.

| Class | Writes | Why |
| --- | --- | --- |
| Craft-attached mesh, blended: boost plume, engine flame mesh, shield and absorb shells, absorb overlays (`Velocity::Attached`, `fs_main_blend_velocity`) | the mesh's own motion (`velocity_of`, from the craft's previous-tick matrix) weighted by alpha | A rigid mesh has a previous matrix, so its motion is exact: about zero under the chase camera, real for an opponent or the `far` and `internal` cameras, where a blanket zero would detach it from its hull. |
| HD exhaust tube (`exhaust.wesl` `fs_main_velocity`) | zero weighted by alpha | Rebuilt each draw with no previous vertices; a tube and trail hugging the nozzle. Scoped to HD: a global zero broke `shake_blur_ground_truth` (Pulse). |
| Other titles' exhaust flare quad and ribbon | masked (the surface behind) | Rebuilt each draw, no previous positions. The ribbon is a world-space trail, which should blur with the world; the Pulse crop at tick 420 shows no visible ghost. |
| Collision and scrape sparks, track-side `.pob` particles, clouds, mist, flashes | masked | World-fixed or short-lived at the contact point; kept blurring with the world. The Pulse wall-scrape frame shows no ghost. |
| Weapon quads, beams, projectile glows | masked | Rebuilt each frame with no previous position, so no honest per-quad velocity. Not reproduced as a ghost; open if one is seen. |
| Drop shadow, track glass, stamps, gantry | masked | Decals on or behind world surfaces: the surface's velocity is the right one. |
| Ghost craft (`render/ghost`) | its own motion, already | Writes velocity from its own previous matrix. |

Measured on the HD frame at tick 300, `high` against `off`, in a 200x126 pixel
box around the flame: 2085 pixels differed by more than 16 levels before and 823
after (no boost); with the forced boost, 907 before and 250 after. The crops
read as the flame sharp again, no smear into the floor. Pulse's plume on a hard
steer (tick 240, forced boost) changes by 6 pixels of 5356: its saturated white
plume hides a smear that is already small, so that frame is not evidence either
way. `crates/mesh/tests/velocity_target.rs` pins the mechanism: `Write` leaves
a blended draw masked, `Attached` writes its motion weighted by alpha.

**Not checked**: both 2026-10-10 fixes were judged on headless captures, where
the forced boost and the airbrake pose apply to the captured frame alone. The
temporal upscaler's history (a windowed run with FSR3) was never exercised, so
whether a ghost survives through reprojection there is open.

## Cost seen by the dynamic-resolution controller

Measured 2026-09-03 on an HD/Fury circuit at 2560x1440: `high` motion blur costs
about 1.7 ms of a 9.3 ms frame, with the scene pass and the FSR 3.1 chain
unmoved. Blur draws through the render extent, so its cost falls with the
resolution like the scene pass's; the controller budgets it as its own meter
(`oag_present::drs`, `crates/game/src/app/session.rs` `blur_cost`).

## The gather on the Deck: bisected, two exact cuts flat (2026-11-09, `deck-gpu`)

The question: can the largest GPU pass of an HD Anulpha Pass race on the Steam Deck be cut with a
byte-identical picture? **No cut was kept.** The largest single span is the circuit's shading, not
this chain; the half-resolution gather is the second, and the two exact changes tried on it measured
flat. The per-pass table and the two attempts are in
[frame-thread-cpu.md](frame-thread-cpu.md), "The Deck's GPU passes on HD Anulpha"; this section
keeps what bounds the gather and what the tiers cost.

**Method.** `RADV VANGOGH`, `dist` `znver2` `perf-probe` container builds of `4cd61908c`, offscreen
over ssh, the maintainer's HD profile (`motion_blur = "high"`, `motion_blur_resolution = "half"`,
shadows `original`, MSAA off, `target_fps = "off"`, render scale 100). One view:

```sh
OAG_RENDER_GPU_BENCH=60 OAG_RENDER_PERF=1 ./oag-game hdfury-ps3-eu-dec.iso \
  --track 'Data\Environments\15_Anulpha_Pass\track.vex' --race --mode single_race --seed 1 \
  --autopilot --no-audio --size WxH --ticks 2500 --render-scale 100 --screenshot out.png
```

Arms interleaved, 2 rounds, each run under the Deck's lock, Deck load 0.8 to 1.7. Spans are
medians of the redraws.

### What the gather is bound by

A diagnostic override (not committed) changed one thing at a time, 1080p, ms, two rounds within
0.3 %:

| Variant | reconstruct (half) |
| --- | ---: |
| as shipped | 1.78 |
| 5 taps instead of up to 15 | 0.74 |
| colour tap replaced by the centre colour | 1.40 |
| `prepared` tap replaced by the pixel's own (this also folds the depth and reach terms to constants) | 0.86 |
| `prepared` tap kept, at an address that stays in cache | 1.63 |
| colour tap kept, at an address that stays in cache | 1.54 |

The cost is linear in the taps and is not cache misses. `RADV_DEBUG=shaderstats`: 32 VGPRs, no
spills, full occupancy, about 210 VALU.

### What a player can already buy

The same bench, `--motion-blur` per run, ms, two rounds:

| Tier | reconstruct 1080p | pipelined 1080p | reconstruct 4K | pipelined 4K |
| --- | ---: | ---: | ---: | ---: |
| `high` | 1.75 / 1.78 | 8.77 / 8.70 | 5.64 / 5.62 | 24.94 / 24.98 |
| `medium` | 1.56 / 1.26 | 9.05 / 8.59 | 5.32 / 5.29 | 24.67 / 24.66 |
| `off` | | 6.19 / 6.28 | | 15.51 / 15.17 |

At 4K the blur costs this profile about 9.6 ms of the 24.9 ms pipelined frame, and `medium` saves
little of it. The levers left on the gather (a 32-bit `prepared` texel instead of 64-bit, fewer
taps) change the picture, so they are a tier decision, not a speed-up.
The fewer-taps lever is now built as the tiers' own caps: "Fewer taps: each tier caps the
gather" below.

## Fewer taps: each tier caps the gather (2026-11-10, `blur-taps`)

**Desktop numbers, not Deck numbers.** Everything below was measured on a notebook (Core Ultra 7
265H) on its NVIDIA RTX PRO 2000 Blackwell Laptop GPU and its Arrow Lake iGPU (`Intel(R)
Graphics (ARL)`, Mesa ANV, selected with
`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json`). The iGPU is the closer proxy for the
Deck; the Deck itself was not available.

**Why the tiers cost the same.** A tier only changed the shutter. The tap count follows the
neighbourhood's reach (one tap per `TAP_SPACING_PX`, 4 px), capped at 15, and the reach is capped
at `MAX_STRETCH` (8 %) of the viewport height: 86 px at 1080p, 173 px at 4K. A racing frame is
mostly fast pixels, so most of them hit the 15-tap cap under `medium` and `high` alike. That is
why `medium` saved almost nothing on the Deck at 4K (the table above).

**What changed.** `MotionBlur::taps` gives each tier its own cap, `high` 11, `medium` 9, `low` 7,
carried to the shader in the uniform's spare slot (`motion_blur::Frame::taps`). The blur keeps its
length at any count: the taps spread over the whole reach, each jittered inside its own
`1 / taps` share of a fixed `SPAN` (15/16 of the reach, which at 15 taps is the old placement up
to rounding). Before that change the outermost tap sat at `taps / (taps + 1)` of the reach, so
7 taps drew a smear 2 rows short of 15's at 60 px of reach; now both reach 27 rows
(`lattice_tests::fewer_taps_keep_the_smears_length`). Fewer taps sample the same span more
coarsely: the per-pixel dither turns the wider spacing into a slightly coarser speckle along a
streak, not into a shorter or banded one.

### Cost per tier

`OAG_RENDER_GPU_BENCH=150 OAG_RENDER_PERF=1`, HD Anulpha Pass, one view, the Deck's profile (blur
`half`), base `b56d129a3` against this change, both `release` `perf-probe`. Arms interleaved, 3
rounds, every run under the gate lock, load 1.4 to 3.5. Medians of the redraws, then the median of
the rounds, ms:

```sh
OAG_RENDER_GPU_BENCH=150 OAG_RENDER_PERF=1 oag-game hdfury-ps3-eu-dec.iso \
  --track 'Data\Environments\15_Anulpha_Pass\track.vex' --race --mode single_race --seed 1 \
  --autopilot --no-audio --size WxH --ticks 2500 --render-scale 100 \
  --motion-blur <tier> --motion-blur-resolution half --screenshot out.png
```

| GPU | Size | Tier | gather (half), before -> after | blur chain | whole frame |
| --- | --- | --- | --- | --- | --- |
| NVIDIA | 1280x800 | high | 0.10 -> 0.08 | 0.32 -> 0.30 | 2.25 -> 2.26 |
| NVIDIA | 1280x800 | medium | 0.08 -> 0.07 | 0.31 -> 0.29 | 2.25 -> 2.25 |
| NVIDIA | 1280x800 | low | 0.06 -> 0.05 | 0.29 -> 0.27 | 2.26 -> 2.22 |
| NVIDIA | 1920x1080 | high | 0.25 -> 0.21 | 0.64 -> 0.59 | 3.15 -> 3.10 |
| NVIDIA | 1920x1080 | medium | 0.23 -> 0.18 | 0.62 -> 0.56 | 3.12 -> 3.02 |
| NVIDIA | 1920x1080 | low | 0.18 -> 0.13 | 0.56 -> 0.51 | 3.07 -> 3.00 |
| NVIDIA | 3840x2160 | high | 1.55 -> 1.31 | 3.03 -> 2.75 | 8.78 -> 8.46 |
| NVIDIA | 3840x2160 | medium | 1.47 -> 1.05 | 2.92 -> 2.50 | 8.55 -> 8.15 |
| NVIDIA | 3840x2160 | low | 1.24 -> 0.82 | 2.69 -> 2.23 | 8.36 -> 7.87 |
| Intel | 1280x800 | high | 0.50 -> 0.36 | 1.44 -> 1.31 | 10.49 -> 10.51 |
| Intel | 1280x800 | medium | 0.41 -> 0.27 | 1.35 -> 1.12 | 10.44 -> 9.71 |
| Intel | 1280x800 | low | 0.31 -> 0.24 | 1.25 -> 1.18 | 10.25 -> 9.92 |
| Intel | 1920x1080 | high | 0.92 -> 0.71 | 2.40 -> 2.15 | 13.21 -> 13.06 |
| Intel | 1920x1080 | medium | 0.83 -> 0.66 | 2.32 -> 2.21 | 13.03 -> 12.74 |
| Intel | 1920x1080 | low | 0.65 -> 0.47 | 2.09 -> 1.93 | 12.31 -> 12.66 |
| Intel | 3840x2160 | high | 1.96 -> 1.39 | 5.02 -> 4.25 | 19.60 -> 17.51 |
| Intel | 3840x2160 | medium | 1.70 -> 1.15 | 4.39 -> 3.87 | 17.50 -> 15.44 |
| Intel | 3840x2160 | low | 1.46 -> 0.89 | 4.21 -> 3.61 | 17.17 -> 15.86 |

- NVIDIA rounds agree within 0.01 ms at 800p and 1080p and 0.05 ms at 4K. The Intel rounds
  scatter by 10 to 20 % (its clock), so its whole-frame column is noise below about 1 ms; the
  gather column moved the same way in every round.
- `medium` now costs clearly less than `high`: at 4K the gather is 1.05 against 1.31 ms (NVIDIA)
  and 1.15 against 1.39 ms (Intel), where before it was 1.47 against 1.55 and 1.70 against 1.96.
- 800p did not regress on either GPU.
- On the Deck the gather is linear in the taps (the bisect above), so the saving at `high` was
  expected to be about a fifth of its 1.78 / 7.15 ms at 1080p / 4K. "The tap caps on the Deck"
  below measures it.

### The tap caps on the Deck

Steam Deck (`RADV VANGOGH`, AC, `powersave`, load 0.4 to 2.0), HD Anulpha Pass, one view, blur
`half`, `OAG_RENDER_GPU_BENCH=60 OAG_RENDER_PERF=1`, `dist` `znver2` builds of `b56d129a3` (base,
before the caps) and `59900b483` (main). Arms interleaved, 2 rounds, medians of the 60 redraws;
the two rounds agree within 0.5 % at every size. Method and command:
[frame-thread-cpu.md](frame-thread-cpu.md), "Four desktop GPU cuts on the Deck". `reconstruct
(half)` is the gather, us (the other chain passes read the same within 7 us: prepare, tile-max,
neighbour-max):

| Tier | 800p | 1080p | 4K |
| --- | --- | --- | --- |
| `high` (15 to 11 taps) | 725 to 587 (-19.0 %) | 1770 to 1399 (-21.0 %) | 8199 to 6424 (-21.7 %) |
| `medium` (15 to 9 taps) | 644 to 478 (-25.8 %) | 1660 to 1158 (-30.3 %) | 7932 to 5399 (-31.9 %) |

The estimate was right: a fifth off `high`'s gather (1.77 to 1.40 ms at 1080p; at 4K 8.2 ms to 6.4 ms, where the
bisect's session read 7.15 ms for the base), and `medium` is now 0.24 ms (1080p) and
1.0 ms (4K) cheaper than `high` where before it was 0.11 and 0.27 ms. The gather's whole-chain
share falls with it: the chain (`motion blur` total) went 1401 to 1160 us at 800p, 3015 to 2470
at 1080p and 12706 to 10293 at 4K at `high`; that includes the composite change below, which the
base predates. The Deck's pictures were not compared; the capture diff is the desktop's, "The
picture" above.

### Whole race

`just bench-render hd --views 1,2h --size WxH --motion-blur high --motion-blur-resolution half
--binary <base|cand> --tag <tag>` (the bench's own HD race, not Anulpha), plus
`just bench-render pulse --size 1920x1080` with the same blur flags for a no-worse check. Arms
interleaved, 2 rounds, under the gate lock, load 1.6 to 5.7 except two 800p runs at 9 to 13 (another
member's build; its numbers sit inside the others'). p50 of every frame, mean of the rounds
(2 for one view and Pulse, 3 for `2h`), ms. `blur` is the chain's GPU timestamps; a split leaves it empty. The final state hash matched
base on every run.

| GPU | Case | Size | blur, before -> after | GPU frame | frame |
| --- | --- | --- | --- | --- | --- |
| NVIDIA | HD, one view | 1280x800 | 0.33 -> 0.32 | 1.58 -> 1.50 | 2.46 -> 2.38 |
| NVIDIA | HD, one view | 1920x1080 | 0.92 -> 0.89 | 3.00 -> 3.01 | 3.73 -> 3.73 |
| NVIDIA | HD, one view | 3840x2160 | 4.80 -> 4.33 | 12.59 -> 11.95 | 13.38 -> 12.72 |
| NVIDIA | HD, `2h` | 1280x800 | | 1.43 -> 1.44 | 3.92 -> 3.95 |
| NVIDIA | HD, `2h` | 1920x1080 | | 2.11 -> 2.13 | 4.77 -> 4.80 |
| NVIDIA | HD, `2h` | 3840x2160 | | 6.22 -> 6.26 | 13.22 -> 12.95 |
| Intel | HD, one view | 1920x1080 | 1.12 -> 1.05 | 4.46 -> 4.38 | 5.92 -> 5.86 |
| Intel | HD, `2h` | 1280x800 | | 3.15 -> 3.15 | 7.30 -> 7.34 |
| Intel | HD, `2h` | 1920x1080 | | 3.89 -> 3.81 | 8.96 -> 8.84 |
| NVIDIA | Pulse, one view | 1920x1080 | 0.75 -> 0.70 | 1.08 -> 1.01 | 1.42 -> 1.36 |

At 1080p on the NVIDIA card the frame is bound elsewhere and the gather's 0.04 ms does not
show. The split at 800p and 1080p is CPU-bound (CPU p50 about 3.6 to 3.9 ms on NVIDIA, 4.4 to
4.6 on Intel), and its rows moved 0.02 to 0.04 ms either way: NVIDIA 1080p rounds 4.72 / 4.81 /
4.77 before against 4.83 / 4.84 / 4.71 after, Intel 800p 7.22 / 7.44 / 7.25 against 7.37 /
7.38 / 7.27. That is inside the rounds' spread, so no gain and no loss there. At 4K one view
gains 0.66 ms of a 13.4 ms frame and the split 0.27 ms.

### The picture

Same race, ticks 2500 to 2502 (578 to 580 km/h, autopilot, in the tunnel past the start), 1920x1080, both gather
resolutions. Metric as in "Grain" above: RMS of the 5x5 high-passed difference from a
reference, over the pixels the blur changed (about 1.36 million at `high`). The reference is
the same build at the same tier's shutter with the cap at 63 (23 taps at 1080p, the count the
4 px spacing asks for).

The cap swept at `high`'s shutter, tick 2500:

| Taps (cap), at `high`'s shutter | half: hp-RMS / mean diff | full: hp-RMS / mean diff |
| --- | --- | --- |
| before (15, old placement) | 0.55 / 0.35 | 1.03 / 0.52 |
| 15 | 0.44 / 0.24 | 0.76 / 0.35 |
| **11 (`high`)** | 0.62 / 0.46 | 1.18 / 0.66 |
| 9 | 0.78 / 0.67 | 1.53 / 0.95 |
| 7 | 1.06 / 1.02 | 2.18 / 1.44 |

Each tier against its own reference, tick 2500:

| Tier | half, before -> after | full, before -> after |
| --- | --- | --- |
| `high` (15 -> 11) | 0.55 -> 0.62 | 1.03 -> 1.18 |
| `medium` (15 -> 9) | 0.51 -> 0.67 | 0.96 -> 1.30 |
| `low` (15 -> 7) | 0.47 -> 0.60 | 0.82 -> 1.16 |

Read as a player would, crops at full size and three consecutive frames: the streaks keep their
length and direction at every count. 11 and 9 differ from 15 only by a slightly coarser speckle
along the brightest streaks (the blue track-edge light, the red advert wall) that does not
change from frame to frame in a way the eye picks out at speed. 7 taps at `high`'s shutter
makes that speckle visible on a still frame and leaves a ragged edge where a wall's smear meets
the dark. At `low`'s own quarter shutter the smear is a third as long, so 7 taps sample it about
as densely as 11 sample `high`'s: the crop reads like its reference, with a hint of speckle on the
blue light. Many `low` pixels still asked for more than 7 taps (the gather fell 0.18 -> 0.13 ms
at 1080p on NVIDIA), so the cap does bind there.

`just frame-compare` scales its first image to the PSP's 480x272 to put it beside the original,
so it does not fit an A/B of two of our own 1080p frames; the metric and crops here stand in for
it. With the blur `off`, the base and this change capture
byte-identical frames at all six of those captures (both gather resolutions, three ticks): no
other pass changed.

### Measured and dropped

- **Tap spacing as a fraction of the reach cap** (`max(4 px, max_px / 21.6)`, which is 4 px at
  1080p and 8 px at 4K) to cut 4K's mid-length smears: the gather at 4K, NVIDIA, 15 taps
  1.57 -> 1.49 ms, and nothing at 11. Most 4K pixels are already at the cap, so the spacing
  rule is not what the gather pays for. Not kept.

## The half-size composite blends onto the scene: no copy (2026-11-10, `blur-composite`)

Claim: the composite plus copy costs measurably less GPU time on desktop NVIDIA and Intel at
`--motion-blur high` on HD Anulpha. **True.** At half resolution the composite's output was
`scene * (1 - smear.a) + smear.rgb` into a scratch target, and `fs_copy` carried scratch home.
The expression is a premultiplied "over", so the composite now returns the smear and the
pipeline's blend (`SMEAR_OVER` in `crates/post/src/motion_blur.rs`: colour `One` + `OneMinusSrcAlpha`,
alpha `Zero` + `One` so the scene's glow-mask alpha stays) lays it on `frame.scene` directly.
The scene is now the composite's render target, so the group no longer binds it as a texture
(the unused `tile_tex` slot holds `tile_b`). The half path has no copy pass; the full-size gather
still reconstructs into scratch and copies home, because its taps sample the scene's neighbours.
The chain's closing timestamp moved to the composite on the half path.

### Measured

Per pass, GPU median, microseconds, `OAG_RENDER_GPU_BENCH=60 OAG_RENDER_PERF=1`, one view,
`--race --mode single_race --seed 1 --autopilot --ticks 600 --render-scale 100 --motion-blur high
--motion-blur-resolution half`, release plus `perf-probe`, 2 rounds interleaved base/candidate
(base = `95ca568b1`). The machine was loaded (load 18 to 50 from other members, recorded per run), so
the absolute numbers are noisy and only the interleaved pairs mean anything. Before = composite +
copy; after = composite. Mean of the two rounds.

| GPU, title | 800p | 1080p | 4K |
| --- | ---: | ---: | ---: |
| NVIDIA RTX PRO 2000 Blackwell, HD Anulpha | 57.4 -> 44.2 (-23%) | 128.8 -> 109.7 (-15%) | 771 -> 608 (-21%) |
| NVIDIA, Pulse default circuit | 53.6 -> 40.9 (-24%) | 134.3 -> 98.9 (-26%) | 808 -> 632 (-22%) |
| Intel (Vulkan), HD Anulpha | 346 -> 249 (-28%) | 738 -> 549 (-26%) | 1458 -> 1004 (-31%) |
| Intel, Pulse default circuit | 346 -> 254 (-27%) | 770 -> 565 (-27%) | 2955 -> 1630 to 2165 (-27 to -45%) |

The saving is the copy (NVIDIA 11 / 25 / 146 us, Intel 79 / 165 / 382 us on HD) plus a smaller
composite on Intel (Intel Graphics ARL, integrated), which no longer loads the scene. On NVIDIA the composite itself got slightly
slower (HD 1080p 103 -> 110 us, 4K 620 -> 634 us in round one: the blend reads the target back), and the copy's removal more than pays for it.
One row stayed unexplained: the untouched `reconstruct (half)` read 180 -> 196 us on NVIDIA HD 1080p in both rounds, and did not move on Pulse
or Intel; the chain total still fell. Whole-chain medians: NVIDIA HD 290 -> 264
(800p), 529 -> 510 (1080p), 2608 -> 2542 (4K) in round one, Intel HD 1309 -> 1190, 2487 -> 2233,
4008 -> 3609. On the desktop NVIDIA part this is tens of microseconds at 1080p, so below a frame's
noise; the Deck number is the one that matters (copy 0.15 / 0.53 ms there, measured below).

### On the Deck

Steam Deck (`RADV VANGOGH`, AC, `powersave`, load 0.5 to 1.6), HD Anulpha Pass, one view,
`--motion-blur high --motion-blur-resolution half`, `OAG_RENDER_GPU_BENCH=60 OAG_RENDER_PERF=1`,
`--ticks 2500`, `dist` `znver2` builds of `95ca568b1` (base) and `59900b483` (this change). Arms
interleaved, 2 rounds, medians of the 60 redraws, us; the rounds agree within 0.5 %. Method:
[frame-thread-cpu.md](frame-thread-cpu.md), "Four desktop GPU cuts on the Deck".

| Size | composite + copy, before | composite, after | blur chain | `reconstruct (half)` | pipelined frame |
| --- | --- | --- | --- | --- | --- |
| 1280x800 | 236 + 68 = 305 | 224 (-26 %) | 1267 to 1176 | 589 to 589 | 5666 to 5554 |
| 1920x1080 | 528 + 146 = 673 | 503 (-25 %) | 2665 to 2485 | 1408 to 1409 | 8123 to 7947 |
| 3840x2160 | 2056 + 531 = 2587 | 1981 (-23 %) | 10935 to 10316 | 6446 to 6419 | 24179 to 23712 |

**The Deck agrees with the desktop**: composite plus copy fell 23 to 26 % (the desktop's range was
15 to 31 %), 0.18 ms of an 8.1 ms pipelined frame at 1080p and 0.47 ms of 24.2 ms at 4K. Unlike
NVIDIA the Deck's composite did not get slower; it got 4 to 5 % faster as well, so the copy's
whole 0.15 / 0.53 ms (1080p / 4K) is saved and a little more. The untouched `reconstruct (half)`
read the same in both arms. The 2026-11-09 session read 0.66 ms at 1080p and 2.37 ms at 4K for
the pair; this session's base reads 0.67 and 2.59 ms (the 4K rows drift between sessions).

### The picture

Blur is our own effect, so this changes pixels. Base against candidate, 8-bit screenshots, same
seed and tick: HD 1080p 1,105,239 of 2,073,600 pixels differ, **every one by 1** (the 4K frame has
one pixel off by 2); Pulse 1080p 1,078,501 differ, 1,077,619 by 1 and 882 by 2; Pulse 4K 272 pixels
by 3 of 8.3 million; HD 1080p at tick 2500: 1,133,632 differ, all by 1. The screenshots carry no scene alpha (every pixel is 255), so the scene's alpha is
kept by construction (the blend's alpha factors are `Zero` and `One`), not by a picture. The streaks, the sharp craft and the HUD read the same
in the candidate frame at full size. The cause is rounding: the blend hardware
multiplies and adds in its own order and rounds once to the target format, where the shader did it
in f32. Some of the changed pixels carry a smear below one 8-bit step, which the
shader's version rounded away. With the blur `off`, HD and Pulse 1080p frames are byte-identical
to base (`cmp`), and so is HD with `--motion-blur-resolution full` (that path is unchanged).
