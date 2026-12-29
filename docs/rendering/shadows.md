# Shadows: a ladder of four techniques, and only one of them is the original's

> **Design, and now mostly status.** Steps 1-6 of [the plan](#the-plan-in-order)
> have landed: the census, the setting (`graphics.shadows`), the `blob` tier,
> the occluder's record arrays and its runtime reader, the 2048 measurement,
> and - first on Pulse - `original`. **`mapped` (step 7) is still design
> **All four tiers are built.** `original` draws on Pulse, Pure, HD/Fury and 2048 by
> each title's own mechanism - authored occluder hulls, a coverage map, the
> road's sun-occlusion atlas on the hull.
> `mapped` is this project's own and works on every title. How many texels the
> maps get is its own setting, [Shadow resolution](#shadow-resolution).
> The page was written before any of it, so the setting's shape was agreed
> before an enum and a menu row made it expensive to change, the way
> [`motion-blur.md`](motion-blur.md) did for its own row.

Three things settled this page's shape, and all three were measured against the
discs rather than assumed:

1. **Pulse's shadows are authored geometry, and the payload's layout is now
   decoded** - see [What the Pulse disc actually authors](#what-the-pulse-disc-actually-authors)
   below. It is *not* a blob sprite and it is *not* a `Mesh` payload.
2. **`shadow` `0x3cb`, `blob` `0x3e0` and `textureBlob` `0x3df` are authored
   zero times** across all 415 `.vex` files on the Pulse PSP disc, so three of
   the four classes the roadmap lists under shadow are inert - the same kind of
   converged negative `PointLight` already is. **"Inert" is about the data, not
   the code, and for `shadow` `0x3cb` the distinction turned out to matter**:
   its registration is what installs the direction every shadow projects along,
   and a live instance would override that direction - see
   [the direction](#where-the-direction-comes-from-and-it-is-authored).
3. **Only Wipeout HD has a usable light rig.** That single fact is what stops
   the ladder being one quality dial, and it is the answer to "we'd need proper
   light sources": yes, and today exactly one title has one.

## Why this is not a Low/Medium/High dial

[ADR-0013](../architecture/adr/0013-anti-aliasing-architecture.md) opens with
"**Not one dial**" because MSAA, a spatial post pass and a temporal one act at
three different points in the frame. Shadows are the same case and worse: a
blob quad, a projected occluder hull and a shadow map act at different points,
compose differently, and **the ladder is not monotonic in quality**. A flat
authored hull projected onto the road can read *worse* than a soft circle on a
track whose floor curves under the craft.

So this follows
[`Reconstruction`](../../crates/display/src/display/reconstruction.rs) - variants
named for the technique - and not
[`MotionBlur`](../../crates/display/src/display/motion_blur.rs), whose "strength,
not technique" framing works only because every one of its tiers is one shutter
fraction of one tick.

| Setting | What casts | What the shape comes from | What receives |
| --- | --- | --- | --- |
| `off` | nothing | - | - |
| `blob` | each craft | HD: the disc's own `ambient_shadow.gtf`; 2048 and Omega: theirs for the Zone craft. Elsewhere: a generated radial falloff, **as a substitute for a missing asset only** | the track ribbon under the craft |
| `original` | what the title itself authors | Pulse and Pure: `Dynamic Shadow Occluder` hulls (`0x3c3` and `0x375`), a craft's own ("Pure's craft") and, on Pure, a circuit's ("A circuit's own shadows"). HD: the disc's four shadow jobs and its `ShadowToAlpha`/`ShadowMap` material flags. 2048: the road's lightmap alpha in a per-craft sun-occlusion atlas, read by the hull (plus the coverage map on the road every title's `original` runs). | per title |
| `mapped` | what moves: craft, wrecks, weapon bodies, the circuit's animated parts (since 2026-10-25; every mesh before) | a two-layer depth map rendered from the light | every mesh in the scene |

**`mapped` is a change of *scope*, not a promotion over `original`.** On a title
whose own mechanism is already a shadow map - which is HD, and possibly 2048 -
it does not render shadows "better"; it renders *more of them*, dynamically,
and in doing so **discards art the disc authored**. See
[What `mapped` actually changes, per title](#what-mapped-actually-changes-per-title).

**The default is per title (decision, 2026-10-11).** A title starts
on `original` where that tier is built and draws, and on `off` elsewhere: Pulse
and HD/Fury `original`; Pure `original` since 2026-12-27; 2048 `original` since 2026-12-08 (the
road's sun-occlusion atlas on the hull, matched against 15 pairs); Omega `off` (its road `S`
is not built - see "2048's and Omega's `original`" below). The answer is
`oag_title::Title::original_shadows`, applied by the game's per-title render
profile (`RenderProfile::for_title`), not by `Shadows`' own `#[default]`, which
stays `off`. Only a profile with no `shadows` key takes it: a settings file
that saved `off` keeps `off`, and since the game writes every key on load,
that is every existing install - only a fresh one (or a hand-deleted key)
starts on `original`. The web build's first run forces `off` as a cost choice
(a per-frame pass on a browser's budget), not because of what `original`
means there. `off` stays the comparison setting either way - the same role
`MotionBlur::Off` plays.

**There is no `raytraced` variant**, and adding one now would break ADR-0013's
own rule that "a row for infrastructure that is not there is worse than no
row." See [Pushing it further](#pushing-it-further-and-what-it-is-actually-blocked-on).

## What the Pulse disc actually authors

Measured across all 382 version-6 `.vex` files in every `.wad` on
`pulse-psp-usa.chd`, and asserted by
[`shadow_occluder_ground_truth.rs`](../../crates/vex/tests/shadow_occluder_ground_truth.rs).

| Class | Count | Note |
| --- | --- | --- |
| `Dynamic Shadow Occluder` `0x3c3` | **129**, in 83 files | the real mechanism |
| `shadow` `0x3cb` | **0** | none authored - but its *registration* sets the shadow direction, below |
| `blob` `0x3e0` | **0** | inert |
| `textureBlob` `0x3df` | **0** | inert |
| `Dynamic Point Light` `0x3c2` | **0** | inert |
| `lensflare` `0x3de` | **0** | inert |
| `DirectionalLight` `0x131` | 142 | already a converged negative; see the roadmap |

Wipeout Pure authors the first two under its own class ids: `Dynamic Shadow Occluder` is `0x375` and `shadow`
`0x37d`, 133 hulls and 4 locators across the 222 `.vex` files of `pure-psp-eu.chd`. **A sweep for Pulse's ids
reads zero of both**, which is how this page once called Pure's shadow tier absent: the ids follow each title's
own class table ([`pure-status.md`](../formats/pure-status.md)), so read them off `oag_vex::vex::classes_of`. The
test pins the file count per disc as well, because a walk that covers less also returns a plausible zero.

### A circuit's own shadows

Six Pure circuits author hulls that stand on the track and shade it: Sol 2 (9), Sebenco Climb (5), Citta Nuova
(10), Chenghou Project (20), Modesto Heights (2) and Vineta K (4). Sol 2's throw the wide band across the road a
third of the way round. The law and its evidence are in
[shadow-occluder.md](../ghidra/functions/psp-pure-usa/shadow-occluder.md): a volume per hull along the locator's
direction, then one black quad at the locator's darkness over the scene layer.

Hulls and light both stand still, so ours cuts the shadow into the circuit once, at load:
`oag_vex::track_shadow` reads the hulls, and `oag_mesh::mesh::track_shadow::darken` splits every scene-layer
triangle at each volume's sides and multiplies the vertex colours inside by what the quad leaves. No pass and no
shader is added, so a frame costs only the extra triangles (8,209 on Sebenco Climb, the most of any circuit). It
is the circuit's art, not a craft's shadow: the SHADOWS setting does not switch it off, and the title rule is
`Looks::circuit_shadow_hulls`.

Three things differ from the original:

1. The quad darkens the fogged colour; ours fogs the darkened one. They agree where the fog is thin.
2. A craft inside the shadow is darkened by the original and not by ours, and the craft's own shadow on road
   the circuit already shades darkens it a second time in ours. The original's one quad darkens a pixel once
   however many volumes mark it.
3. A hull under an `Anim Transform` casts nothing (Chenghou's train, Modesto's monorail). The loader line counts them.

Pulse authors such hulls on four circuit files. That rule is unread there: checked, applies, not wired.

Both console ports show these, by the same cut:

- **3DS**: the converter darkens the circuit's vertex colours as the loader does (`ports/n3ds/packer/src/shadows.rs`).
- **PSP**: the race draws the disc's own vertices, so `ports/psp/race/src/bands.rs` cuts at load and keeps only the
  dark pieces (`track_shadow::pieces`, the triangles of the finest tier that `darken` darkens), and draws them as
  black blended triangles over the solid road, before the pads and the blended scenery. Positions are 16-bit per
  batch, within 0.006 units on the worst circuit. The view is pulled towards the eye by a share of the distance
  (`craft_shadow::pulled_view`). The PSP port draws no fog, on the road or on these. `nobands` in `quick.txt`
  leaves them out. A black triangle has no texture to keep a fence's holes open, so cutout batches stay unshaded on
  the PSP: 49 of Chenghou's 9,798 dark triangles, none on the other five circuits.

| Circuit | dark triangles | bytes on the PSP |
|---|---|---|
| Sol 2 | 10,486 | 198,892 |
| Chenghou Project | 9,749 | 195,194 |
| Citta Nuova V | 8,321 | 160,974 |
| Sebenco Climb | 4,621 | 87,440 |
| Vineta K | 662 | 13,836 |
| Modesto Heights | 355 | 7,020 |

Drawn a picture over a whole race in PPSSPP, after the section and view culling: Chenghou mean 1,419, worst 3,000;
Sol 2 mean 1,651, worst 4,091 (Chenghou's taken with its 49 cutout triangles still in).

On a PSP-3000, whole races of eight craft on autopilot, without against with the circuit shadows:

| Circuit | pictures a second | frame mean ms | build ms | lowest free B |
|---|---|---|---|---|
| Sol 2 | 54.2, 54.1 to 54.0, 53.9 | 18.76, 18.78 to 18.88, 18.90 | 4.47 to 4.52 | 29,670,144 to 29,218,560 |
| Chenghou Project (one run each) | 54.1 to 53.8 | 19.04 to 19.19 | 5.29 to 5.38 | 26,158,848 to 25,961,984 |

The dark triangles a picture there were mean 1,610, worst 4,091 on Sol 2 and mean 1,398, worst 3,000 on Chenghou. The
cut takes up to 0.98 s of the load (0.51 s on Chenghou). State hashes are equal with and without. Not measured on a
real 3DS.

On the 3DS the cut adds triangles to the converted circuit: Chenghou 11,994 (pack +340,552 bytes), Sol 2 8,814
(+219,708), Citta Nuova V 7,950 (+198,952), Sebenco Climb 6,035 (+155,876), Vineta K 1,053 (+30,196), Modesto
Heights 478 (+12,036).

### Pure's craft

Every Pure craft authors two hulls, near and far (`shadowShape`, `shadow_lodShape`), and the original draws the
craft's shadow with Pulse's own function and constants. It is visible under the craft in nearly every original of
the 72-place Pure tour. An earlier search concluded that Pure authors no shadow; it looked for Pulse's class ids.

- **Direction and darkness** are the circuit's where it has a `shadow` locator and Pulse's defaults elsewhere, the
  same pair its own hulls use (`crates/raceplay/src/shadow.rs`, `take_circuit_light`).
- **Strength does not depend on height.** The volume reaches the craft's height plus 10 units and the quad's
  darkness is one constant, so ours casts at full strength within that reach and nothing beyond
  (`RaceSim::hull_placements_of`). The fade of the `blob` tier is this project's own. For a craft in the air the
  height the original adds is taken as the ride height: chosen, not measured.
- Every craft of a field casts. That is read (`ShadowOccluder_Submit` queues each hull), not photographed.

Both console ports cast by the same law (`RaceSim::hull_placements_of` and `craft_shadow::take_locator`) since
2026-12-28. Their renderers cannot move a depth in a fragment pass as `shadow.wesl` does, so the pull towards
the eye ([below](#the-drawn-road-stands-above-the-collision-floor)) is applied per vertex: the 3DS in its vertex
shader (one `pulled` switch, both eyes), the PSP on the processor (`craft_shadow::Pull`). The 3DS lays near
hulls on the road and the PSP leaves all of them on their plane.

So the consoles can show a shadow the desktop does not: on Pure's Vineta K at tick 380 one rival's shadow is
drawn flat (PSP, 3DS, and the desktop with the laying switched off) and is missing from the desktop's laid
one. Whether the laying buries those points under the drawn road or drops them is not determined.

Pulse uses the same path, so both titles changed on 2026-12-27. Mean grey difference to the originals, both sides
drawn with SHADOWS: ORIGINAL (on Pure that used to be the coverage map; its default was `off`):

| Tour | Before | After | Best place | Worst place |
| --- | ---: | ---: | --- | --- |
| Pure, 72 places | 3.790 | 3.594 | `mandrashee/lap-33`, rmse 0.044 to 0.034 | none worse |
| Pulse PSP, 192 places | 2.686 | 2.597 | `the-amphiseum-white/lap-50`, rmse 0.046 to 0.026 | `orcus-white/lap-50`, rmse +0.0013 |
| Pulse PS2, 192 places | 6.132 | 6.093 | `moa-therma-white/lap-33`, rmse 0.093 to 0.088 | `orcus-white/lap-50`, rmse +0.0003 |

Against Pure's old default, no craft shadow at all, no place is worse either (rmse +0.0001 at most).

What it costs is the next section's subject.

**Open:** the original of `orcus-white/lap-50` shows no craft shadow where ours draws one, before and after.

### What the craft shadow costs

All of it is CPU, in the hull gather (`oag_raceplay::hull_gather`), once a tick for all craft and all views; the GPU
does not move. Pulse pays it too. Laying the points on the road was 80 % of it (timers in a release build): about 740
casts a tick on Pure and 500 on Pulse, each against 5 to 7 road triangles, so the walk was never wide. The time went
into looking the points up (twelve lookups a triangle with the standard hasher) and into building a whole hit report
for each cast. Each point is now placed once, and a hull's few road triangles are kept beside it
(`craft_shadow::floor::FloorPatch`).

Measured 2026-12-27, before and after that change, on a busy machine (load 35 to 70):

| | Pure | Pulse |
| --- | --- | --- |
| The gather alone, µs a tick, best of 5 alternating runs, 3 circuits each | 230-253 to 102-112 | 123-150 to 61-82 |
| Whole race, 8 craft, CPU a frame, median | 942 to 704 µs (569 without the shadow) | 1,072 to 971 µs |
| The same, 99th percentile | 1,821 to 1,554 µs (1,295 without) | 1,942 to 2,027 µs, inside the noise |

The race rows take each frame's lowest time over six alternating runs, which the race being deterministic allows: single
runs of one binary differed by more than the shadow costs. Two binaries that draw Pulse alike still differ by 43 µs
at the median and 160 at the 99th percentile. The vertices are the same to the bit on all six circuits, and so are 36
frames drawn at six places of three circuits of each title.

### The drawn road stands above the collision floor

The hull's polygon is laid on the collision floor. Measured 2026-12-27 as the height of each drawn near-level
triangle's centre over that floor: Pulse's default circuit stays within 0.075 at the 95th percentile, and the
eight Pure circuits measured reach 0.16 to 0.69. The polygon's `LIFT` is 0.15, so on Pure parts of it, and at two
Citta Nuova places all of it, lay under the road and did not draw. The original's volumes are tested against the
drawn road's depth and cannot be buried.

`oag_mesh::craft_shadow::DEPTH_PULL` depth-tests the polygon two units nearer the eye and leaves its place on
screen alone; a higher `LIFT` would have moved the shadow. Two is **chosen, not measured**: at the chase camera's
angle it covers the largest of those heights. The pass draws before the hulls, so it cannot put a shadow on a craft.
`shadow_hull_depth.rs` counts the pixels.

Measured again 2026-12-29 over every forward circuit of the three discs, as the height of each drawn near-level
triangle's centre over the collision floor within 1 unit above and 2 below it (so no height over 2 can appear, and the
worst place saturates there): the 95th percentile is 0.15 to 0.26 on Pure's circuits except Sebenco Climb at 0.92
(99th 1.63), and 0.03 to 0.48 on Pulse's (PSP and PS2). The pull was not changed: the shadows missing at Vineta K
were never uploaded ("Room for a full field's hulls").

### Room for a full field's hulls

A full field's shadows on Pure, Pulse PSP and Pulse PS2 were partly missing on the desktop: the last slots' hulls
were never uploaded. The draw buffer held 1,968 hull vertices, a figure from before `HullShape::lay_on` split every
triangle in four, and `Batch::refill` truncated without a word. The polygons were dropped, not buried: at Pure's
Vineta K, 380 ticks of the autopilot, the eight hulls gather 2,520 vertices, so slot 5 was cut and slots 6 and 7 were
absent.

Measured 2026-12-29 on a full field over every forward circuit, 3,000 ticks of the autopilot, gathered every 20:

| Title | Peak hull vertices | Over 1,968 |
| --- | --- | --- |
| Pure (8 circuits) | 2,808 to 3,048 | nearly every tick |
| Pulse PS2 (16 circuits) | 2,064 to 2,280 | many ticks |
| Pulse PSP (12 circuits) | 1,824 to 2,076 | a few ticks |

The buffer is now `MAX_QUADS * MAX_LAID_VERTICES`, 9,216 vertices: room for every craft at
`oag_mesh::craft_shadow::MAX_CAST_TRIANGLES` (96) cast triangles, four each once laid. The most measured on a drawn
craft hull, over 4,000 light directions, is 74 triangles on Pure, 62 on Pulse PS2 and 42 on Pulse PSP, in up to 7
rings (downloadable craft not measured); the margin above 74 is **chosen, not measured**. An overflow now warns once.
`a_full_field_s_laid_hull_shadows_all_fit_the_draw_buffer` (`shadow_ground_truth.rs`) holds Pure's Vineta K and
Pulse PS2's 09_Track to it. The fault is in v0.5.0, which has the split and the old room.

2048 and Omega: **checked, differs**. The loader finds no occluder hull for any of the 8 slots on 2048 (nor on HD),
so their `original` is the coverage map and never fills this buffer; Omega's `original` is `Unbuilt` and was not
rendered. The 2048 and HD stills at tick 380 are identical before and after. The 3DS port keeps its own caps (7,296
indices and 1,872 points over 16 rings); the fields measured here peak at 254 cast triangles, under both by
arithmetic, not run.

### The occluder payload closes at `0x50 + 32n + 16m`

`n` is a `u16` at `+0x00`, `m` a `u16` at `+0x02`, and that expression equals
the payload length on **129 of 129** nodes, across at least twelve distinct
`(n, m)` pairs and payload lengths from 272 to 4432 bytes. A wrong stride does
not fit twelve independent pairs, which is the same closure argument that
settled `WO Track`, `section` and the skycube.

The `0x50` header, as far as it is read:

| Offset | Content | Evidence |
| --- | --- | --- |
| `+0x00` | `u16` n | closure |
| `+0x02` | `u16` m | closure |
| `+0x04`, `+0x08` | stale PSP main-RAM pointers, some zeroed | values like `0x09fca65c` sit in PSP RAM; the skycube payload has the same kind of baked pointer |
| `+0x0c`..`+0x24` | bounding box, min then max, packed 3+3 floats | a real box on 129/129 |
| `+0x24` | `u32` `5` | **129/129** |
| `+0x28` | `f32` `1.0` | **129/129** |
| `+0x30`..`+0x50` | leans shadow-relevant: `min.y` is floored toward the ground plane on most (not all) nodes above it, `max.y` patched with the true value on some (not most) nodes where the packed box is invalid | 97/129 match within `1e-6` tolerance, which hides some hard-zero substitutions as "matches" against the `~1e-38` denormal sentinel; of the rest, 12/14 positive-`min.y` nodes are floored and 16/54 denormal-`max.y` nodes are patched - neither exceptionless nor explained - [`shadow-occluder.md`](../ghidra/functions/psp-pulse-usa/shadow-occluder.md) |
| `+0x50` | `n` records of 32 bytes, **each beginning with a unit vector** | 129/129 |
| `+0x50 + 32n` | `m` records of 16 bytes: `(w, x, y, z)` with `w` first, `w == 1.0` on every record on both discs | 129/129 |

### Both record arrays are decoded: `n` planes and `m` vertices

- A **32-byte face record** opens with a unit plane normal (3 x `f32`, on
  129/129), carries a `u32` at `+0x0c` giving that face's vertex count - 3 or
  4, never anything else - and then the two `u16[4]` arrays below.
- A **16-byte vertex record** is `(w, x, y, z)` with **`w` first**, and
  `w == 1.0` on every record on both discs. A homogeneous point.
- **`m` counts slots, not vertices**: 150 slots across the Pulse disc sit at
  the origin, unused.

`pulse_mine` decodes to a **tetrahedron** - four unit normals, one straight
down and three up-and-outward at 120 degrees, over four vertices whose
component-wise extent is *exactly* the declared bounding box. `pulse_bomb` is a
**pentagonal frustum**: five vertices at `y = 2.6341` over five at
`y = 2.1059`, plus two spare slots. Both are convex hulls of a weapon pickup,
which is what the class name promised.

### The 16 bytes at `+0x10` are the edge graph, and it closes on itself

The last unread field, read 2026-09-04, and the one drawing an occluder was
waiting on. A face record's tail is two four-slot `u16` arrays:

| Offset | Content |
| --- | --- |
| `+0x10` | `u16[4]`, the face across each edge - `0xffff` where there is none |
| `+0x18` | `u16[4]`, vertex indices, the fourth repeating the first on a triangle |

Edge `s` runs from vertex slot `s` to slot `s + 1`, wrapping, so the loop is
closed whatever the count and the runtime can walk four edges unconditionally.
Measured across all 129 nodes and 4,381 faces on `pulse-psp-usa.chd`, and
asserted by
[`shadow_occluder_ground_truth.rs`](../../crates/vex/tests/shadow_occluder_ground_truth.rs)'s
`the_face_records_index_the_vertex_array_and_each_other`:

- **Adjacency is reciprocal on 14,328 of 14,328 edges.** The face named across
  an edge owns that same edge. This is the closure argument: a wrong stride or
  a wrong offset does not produce a consistent edge graph on fourteen thousand
  edges.
- **Every vertex index is in range**, 4,381 of 4,381 faces; every count is 3 or
  4 (3,184 triangles, 1,197 quads) and nothing else.
- **Every `0xffff` edge is owned by no other face**, 4,381 of 4,381. On 4,377 of
  them the only such edge is a triangle's degenerate fourth (`v0` to `v0`); the
  other four faces are two flat two-face hulls (`Data.wad#242`, `#244`) with
  twelve genuine boundary edges between them. One rule, exercised twice.
- **Every triangle is coplanar with its own declared plane**, 3,184 of 3,184,
  and its declared normal agrees with the geometry of the three vertices it
  indexes to within **0.028 degrees** - two quantities stored in different parts
  of the record, agreeing.

**Quads are not planar, and that is authored rather than a decode error.** 300
of the 1,197 spread further than `1e-4` of their hull's own scale from their
declared plane, the worst at `5.3e-2`: bilinear quads out of an exporter. A
sliver quad's first three vertices can even describe a normal 180 degrees from
the declared one, which is exactly why the normal check above is stated over
triangles - three points always describe a plane, four authored ones need not.
The runtime tests against the record's own declared normal, so none of this
costs it anything.

**Two faces of 4,381 are odd and are carried rather than rejected**:
`Data.wad#840` `shadowShape` face 13 of 110 winds against its own normal, and
`Data.wad#744` `shadowShape` face 9 of 18 has no area. Refusing them would
refuse two whole hulls over two faces, and only a caller building a volume can
decide what to do with a reversed face - `oag_vex::shadow_occluder`'s
`Face::winding` is how it asks.

The parser is [`oag_vex::shadow_occluder`](../../crates/vex/src/shadow_occluder.rs),
whose `Occluder::silhouette` is the edge walk this layout exists for: an edge is
on the silhouette when exactly one of the two faces meeting there faces the
projection direction, which the `+0x10` array answers in one lookup instead of a
search.

**The box is authored rather than derived**, so the disc-wide assertion is
containment and not equality. The counter-example is instructive:
`BEData.wad#20` is a *flat* hull with all eight vertices at `y = -0.06195458`
that declares its `y` maximum as the denormal `0x00800000` - a value no
extent computation would produce.

Confidence: **layout 88** (exact closure, 129/129, twelve independent
`(n, m)` pairs). **Interpretation now 92**, up from 85 on 2026-09-04 when the
index arrays were read: the reciprocal edge graph closes over 14,328 edges and
a triangle's two independently stored descriptions of its own plane agree to
0.028 degrees. Two things keep it out of the 95-100 band - no runtime trace of
`Shadow_RenderOccluderVolume` exists, and the second title's six hulls re-prove
the *payload* closure rather than this indexing.

### Where the direction comes from, and it is authored

**Read 2026-09-04**, and it is the last thing `original` on Pulse was blocked
on: a shadow cannot be drawn without a direction, and picking one would have
been an invention.

`Shadow_RenderOccluderVolume` projects along `(1, -10, 2)` normalized -
`(+0.09758954, -0.97589540, +0.19517908)`, 12.60 degrees off straight down.
The ratios are what settle it: `z / x` is *bit-exactly* `2.0` and `y / x` is
`-10.0000003`. The vector is `4.8e-6` short of unit, uniformly, which is one
normalize done with a fast reciprocal square root rather than an exact one -
so `oag_pulse::shadow::AUTHORED_AXIS` carries the shipped bits rather than a
recomputed exact vector. It is a **local** axis: the node's own world matrix
carries it into world space, so a craft's shadow direction tilts with the
craft.

The constant lives in `.bss` at `0x08b62540` (`g_shadow_direction`) and is
written by `Shadow_RegisterClass` (`0x08923518`) from four immediates, in the
same function that registers class **`0x3cb`** - `shadow`. A second address,
`g_shadow_direction_override`, is selected instead while any `shadow` node is
alive, and since the disc authors none, the constant is what every shipped
scene uses.

**Why it read as unfindable before**: both addresses are reached through PRX
relocations with `addr_base = 1`, so the loader adds segment 1's base and the
obvious reading of the `lui`/`addiu` pair lands inside `.text` instead - the
same trap `shield-pickup.md` records. Full instruction-level evidence,
including the relocation entries, is on
[`shadow-occluder.md`](../ghidra/functions/psp-pulse-usa/shadow-occluder.md#the-projection-direction-is-normalize05--5-1).

Confidence 88 on the value, 82 on the override.

**Measured 2026-10-21 (`pulse-hull-plume`): the axis is a world vector, not
turned with the craft.** The `vtfm4` reads as a local axis through the node's
matrix, but the original's pictures say otherwise. Sweeping the casting axis's
`x` and `z` over multiples of the authored values on 8 PSP grid pairs (headings
-z, +z, -x, +x and 76 degrees between) scored the shadow-box grey difference
(rows 236-272, columns 170-310 of the 480x272 frame, against the fixed
`theirs.png`). The best axis in the craft's own frame turned with the heading
as a world-fixed vector does: Talon's Black (heading -x) wanted local
`(+0.195, -0.098)`, which is world `(-0.098, -0.195)` in the craft frame's
convention, Moa Therma White (heading -z) the reverse, and no craft-local
constant reproduces both. Casting along `AUTHORED_AXIS` as a **world** vector
(`oag_pulse::shadow::WORLD_AXIS`) leaves no one of the 24 grid pairs worse
(whole-frame mean grey difference 0.02 to 0.23 lower on 20, unchanged on the 4
whose craft already pointed where the world axis does: Amphiseum White,
Basilico Black, Moa Therma Black, Outpost 7 Black), and the shadow-box mean
falls from 4.86 to 2.69 (Moa Therma White 4.80 to 1.66). What the node matrix
holds for a craft's shadow node is not read; the instruction page stays as
written and the open question is which matrix `self+0xb0` is for that node.
Those grids are all level; a bank is the next section.

### The direction is the world's on a bank too

The axis is not turned with the road. Ours once carried it with the road's tilt, a choice made because a plain
world axis thrown at a 52 degree wall slid the shadow five units down the slope. The tour's banked places decide
it (2026-12-27): with the world's axis no Pure place is worse and Pulse's `the-amphiseum-white/lap-50` lands on the
original's shadow, rmse 0.046 to 0.026.

The slide was a wrong ground, not a wrong axis. The contact now comes from a ray along the shadow's own direction
instead of straight down the craft, so a craft on a steep wall shades what lies below it, and **a craft upside down
in a loop shades nothing**: the direction points away from the road it flies on. The originals agree.
`shadow_stability_ground_truth` holds the polygon to the floor over the same windows.

### Two populations, and they are not the same feature

| | Count | Box centre | Node names |
| --- | --- | --- | --- |
| local-space | **119** | at the origin | `shadowShape`, `shadow_lodShape`, `shadow_agsShape`, `shadow_mineShape`, `shadow1Shape`, `shadowlodShape` |
| world-space | **10** | hundreds of units out | unnamed |

The named 119 are per-object and carry a LOD variant, and `shadow_agsShape`
names a team (AG Systems) while `shadow_mineShape` names a weapon - so these are
**a craft's and a pickup's own shadow hull**. The unnamed 10 sit at track
coordinates with extents up to 882 units: **track-side occluders**, a different
job. A tier that draws one is not drawing the other, and the plan below builds
the 119 first because that is the shadow a player looks at.

## What Wipeout HD authors, which is a real shadow-map pipeline

HD is the best-evidenced title and the only one with a light to cast from. All
of this is already read and recorded:

- A sun direction, a sun colour and an ambient constant in the `.envsettings`
  beside `track.vex`, **already decoded and already drawn through**
  ([`envsettings.md`](../formats/envsettings.md)).
- Four distinct render jobs, and **their names bound the feature**:
  `RenderModelShadowMaps` and `RenderSpotShadowMaps` generate, then
  `RenderModelShadowsOnTrack` and `RenderModelAmbientShadowsOnTrack`
  composite - *onto the track*. They sit at positions 4, 5, 9 and 10 of the
  thirteen-job frame order ([`rcsmaterial.md`](../formats/rcsmaterial.md),
  "The frame's pass order"). **This page used to say "the receiver is the
  road, not the scene" here, and that was wrong by half - read 2026-09-21**:
  `Job RenderShips` itself opens with a second per-ship map, the track
  within ten units of the craft drawn from the sun through its own
  `SunOcclusionLightmap`/`SunOcclusionVertex` technique, and the hull's
  `ShadowMap` variant gates its sun by that map times its own depth map. The
  craft is a receiver of the road's baked shadow - see
  [`ship-sun-occlusion.md`](../ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md)
  and [the hull section below](#hds-hull-is-a-receiver-too-of-the-roads-own-mask).
- Material flags `ShadowToAlpha`, `ShadowMap`, `Spot0`..`Spot3`, with
  `ShadowToAlpha` bound to the shadow compositing pass at `0x405d48`.
- Sampler names `shadowMapTex` `0x730df9ee` and
  `directionalLight0ShadowTex` `0x9becc725`; `shadowMatrix` and
  `paraboloidReflectionTex` are named in the engine's parameter table
  ([`rpcs3-capture.md`](../reverse-engineering/rpcs3-capture.md)).
- The lightmap's **alpha is a baked shadow mask**, and the renderer already
  reads it ([ADR-0026](../architecture/adr/0026-hd-authored-lighting-is-linear.md)).
- Nine `ambient_shadow.gtf`, 128x64, one per team, **fully decoded, and now
  drawn by the `blob` tier below**
  ([`gtf.md`](../formats/gtf.md#the-9-b8-files-are-ship-shadows-and-their-own-remap-broadcasts-them)).

Those nine are the reason the `blob` tier is not an invention on HD: the disc
ships the craft's soft silhouette as a texture, so `blob` **plays the disc's
own image** and falls back to a generated circle only for a title that has no
such asset. **With one qualifier, read 2026-09-11**: HD/Fury itself never
draws them - `Job RenderModelAmbientShadowsOnTrack`'s run function is empty
and the compiler that would bind `ambientShadowTex` is unreferenced dead
code ([`shadow-model-maps.md`](../ghidra/functions/ps3-hdfury-eu/shadow-model-maps.md)).
The asset is the disc's; the decision to draw it is this project's. That is the narrow case the never-invent rule allows - a substitute
for the missing asset alone, never an override of data we do have.

### Which craft have a disc silhouette, per title (census, 2026-10-06)

Searched every archive, patch and DLC pack each title holds, by name, for
`ambient_shadow` and `shadow` in a texture directory, and the executables for a
path that names one. A silhouette is found **beside the race's hull model**
(`shadow::silhouette_entry`), so it follows whatever hull a mode flies.

| Title | Silhouettes on the disc | Which craft | Wired |
| --- | --- | --- | --- |
| Pulse (PSP, PS2) | none: `blob` `0x3e0` and `textureBlob` `0x3df` authored 0 times in 415 `.vex` | none | labelled generated falloff, a stand-in |
| HD / Fury | nine `/data/ships/<team>/textures/ambient_shadow.gtf`, 128x64 `B8` | ag_systems, assegai, egx, feisar, goteki, piranha, qirex, triakis, zone | drawn; **Icaras and Auricom ship none** |
| 2048 | one: `hdships/Zone/Textures/Ambient_Shadow.gxt`, 128x64 | the Zone hull only | **drawn in Zone races** (every slot flies that hull) |
| Omega | one: `hdships/zone/Textures/Ambient_Shadow.gnf`, 128x64 | the Zone hull only | **drawn in Zone races**; `Zone_VR/Textures/Ambient_Shadow.gnf` (patch `data08`, 128x64) is VR's hull, VR is not planned |

- **2048 and Omega's native craft ship none** (2048's twenty `Ships\<team>2048\<n>`
  and twelve HD-derived teams, Omega's roster), in any archive, patch (v1.04,
  1.07) or DLC pack, under any `shadow`/`blob` name. Only environments
  (`ds_stone_shadows`), crowds, particles (`dark_blob`) and a rocket-trail
  material match, none of them a craft's. A non-Zone race on either title keeps
  the generated falloff for every slot, and `Scene::shadow_geometry`'s WARN
  fires, truthfully, when the player chooses the `blob` tier.
- **HD's Icaras and Auricom** ship no `ambient_shadow` in `DATA02`/`DATA03` or any
  other archive; the same WARN counts them.
- **No executable names the file.** HD, 2048 v1.04 and Omega (base and patch)
  carry no `ambient_shadow` path literal, and the models (`ship.vex`, 2048's
  `ship.rcsmodel`) do not name it either; HD's engine has the strings
  `AmbientShadow`, `ambientShadowTex`, `ambientShadowMatrix` and
  `ambientShadowBlendFactor`, 2048's `AmbientShadow`, Omega's none. So the
  path is the directory convention the nine HD files prove, not a recovered
  name; whether 2048 and Omega's own code ever binds theirs is **unread**.
  The disc's image is played regardless, as on HD.
- **Same image three times.** The decoded Zone silhouette matches HD's `zone`
  one in size, in the red channel `shadow.wgsl` reads, and in row order
  (`crates/raceplay/tests/shadow_ground_truth.rs`,
  `zone_craft_blob_shadow_is_the_discs_own_on_2048_and_omega`): the row-sum
  profile is within a tenth of HD's straight and ten times that reversed, so
  Omega's `.gnf` needs **no** row flip, unlike its eight `bottom_up_gnf`
  front-end images. A mode-aware path also means an HD Zone race now takes
  `zone`'s silhouette rather than the player's team's, matching its hull.
- **Cross-check 2048 vs Omega: ported.** One reader (`assets::decode_texture`)
  and one lookup serve both; each title has its own disc-backed assertion in
  the test above. What differs is only the container (`.gxt` Vita swizzle,
  `.gnf` PS4) and the directory case (`Zone` against `zone`).

## What `mapped` actually changes, per title

The ladder is not monotonic, and this is where that bites hardest. Asked
whether `mapped` improves on HD, the honest answer is *it depends what you are
measuring*, and on one axis it is a regression.

| | Pulse | HD / Fury | 2048 |
| --- | --- | --- | --- |
| what `original` is | 129 authored occluders, mechanism unread | a real shadow-map pipeline, **models onto the track**, plus a stencil-volume path | a track-proximity projection plus precomputed per-circuit ship environment shadows |
| the light it casts from | **none** - no usable rig, see below | the sun in `.envsettings` | **its own `ShadowLight`**, stated apart from the sun |
| `mapped` adds | a craft's real silhouette where the disc has one hand-placed hull per object, on the road, walls and other craft | ship-on-ship, ship-on-scenery, moving scenery; cascades; a resolution the PS3 could not afford | the same, plus shadows that are not tied to track proximity |
| `mapped` **costs** | the hand-placed hull's look | nothing authored since 2026-10-25: the still scenery casts nothing, so the lightmap's baked shadows stand alone, and the hull keeps the sun-occlusion map's road darkness | likewise; the precomputed environment shadows stand |

That middle-column cost is the reason `original` stays the default on HD even
once `mapped` exists. HD's static shadows are painted into the lightmap alpha
and the renderer already reads them
([ADR-0026](../architecture/adr/0026-hd-authored-lighting-is-linear.md)); a
cascade that replaces them replaces an artist's decision with a shadow-map
projection, and this project's whole premise is that the disc's answer wins
where the disc has one. `mapped` is therefore offered as *more shadows*, not as
*better shadows*, and whether it looks better on HD is a screenshot comparison
nobody has run.

### 2048 measured, 2026-09-02: its own runtime, and it is not HD's

**Measured, not inherited.** The string tables of all three executables were
compared directly - `data/extracted/vita/PCSF00007/patch-v104/eboot.elf`,
`data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/EBOOT.elf` and Pulse's
`BOOT.BIN` - and 2048's `.vex` corpus was swept the same way Pulse's was.

**2048 does not have HD's shadow-map pipeline.** Every one of HD's four job
names is absent, and so is every sampler it binds:

| Only HD | Only 2048 | Both |
| --- | --- | --- |
| `Job RenderModelShadowMaps`, `Job RenderSpotShadowMaps`, `Job RenderModelShadowsOnTrack`, `Job RenderModelAmbientShadowsOnTrack` | `track_proximity_shadow_vp` / `_fp` | `Shadow_Importer.cpp` / `.h` |
| `shadowMapTex`, `shadowMapTexSize`, `directionalLight0ShadowTex`, `textureSpot0..2ShadowTex`, `ambientShadowTex`, `ambientShadowMatrix`, `ambientShadowBlendFactor` | `shadowLightDirection`, `shadowLightSpecularDiffuse`, `shadowFactors`, `ShadowColour`, `shadowMap` | `shadowMatrix`, `ShadowSelect`, `AmbientShadow` |
| `ShadowToAlpha`, `ShadowMap`, `LiveStencilShadow_vp` / `_fp`, `/shadow.stencilvolume` | `Lighting.ShadowLight direction`, `Lighting.ShadowLight specular colour`, `Lighting.ShadowLight diffuse nova scale`, `Lighting.Ship shadow direction` | `Dynamic Shadow Occluder`, `Lighting.Debug.Draw Ship Shadows`, `RocketTrail_Shadow_triangle` |

What 2048 does instead, on the evidence of its own names:

- **A track-proximity projection.** `track_proximity_shadow_vp`/`_fp` is a
  shader pair, and the name says the shadow is placed by *proximity to the
  track* rather than by sampling a depth map. The **container** is now read -
  [`docs/formats/gxp.md`](../formats/gxp.md), 97,899 of 97,899 GXP programs
  decoding across the executable and all three packages - and it says two
  things this page could not say before. `track_proximity_shadow_fp` is one of
  `eboot.elf`'s 67 programs and **binds no parameter whose name contains
  "shadow"**, so whatever it draws it does not sample a named shadow texture.
  And the *track's* shadow term is a **single-channel sampler called
  `shadowMap` at texture unit 3**, bound on 1,799 fragment programs
  immediately beside `lightmap` (4,467, unit 1, four channels) and
  `occlusionMap` (1,895, unit 2) - so it is a one-channel texture sampled per
  pixel with the lightmap, not a depth map the renderer projects and compares
  (**superseded 2026-10-19**: the receiver is a depth compare, see the 2048 and
  Omega section below).
  That is a mechanism, and it is inconsistent with HD's shadow-map pipeline in
  the same direction the string comparison above already pointed. **What the
  shader itself computes is still unread**: the USSE instruction stream is
  located exactly and not decoded, which is where the PS3 pair
  ([`scripts/ps3-microcode.py`](../../scripts/ps3-microcode.py), 37,461 of
  37,461 HD blocks) still goes further than the Vita one.
- **A second, separate kind**, precomputed per circuit: the memory budget line
  `**** PRECOMPUTED TRACK (SHIP ENV SHADOWS) (main uncache=%.2fkb, vram=%.2fkb) ****`
  reports its own cost, and `Lighting.Debug.Draw Ship Env Shadows` toggles it
  apart from `Lighting.Debug.Draw Ship Shadows`.
- **A light of its own for them.** `Lighting.ShadowLight direction`,
  `... specular colour`, `... diffuse nova scale` and `Lighting.Ship shadow
  direction` are a shadow light stated separately from the sun. **This is the
  one title that answers the light-source question outright** - it authors a
  direction specifically for ship shadows.
- Six `DirectionalNovaTextureNoShadow*` permutation names appear 507 times
  each, so its shader set is permuted on shadow presence.

### The occluder class survives the whole lineage, and 2048 proved the closure

The `.vex` sweep expected zero and **found six**, which is the more useful
answer. All six are weapons, shipped twice over
(`data/Weapons/` and `data/Weapons2048/`):

| File | Node | n | m | bytes |
| --- | --- | ---: | ---: | ---: |
| `pulse_bomb.vex` | `shadowShape` | 11 | 12 | 624 |
| `pulse_mine.vex` | `shadow_mineShape` | 4 | 4 | 272 |
| `pulse_shuriken.vex` | `shadowShape` | 8 | 8 | 464 |

**Every one closes at `0x50 + 32n + 16m`, carries the same `+0x24 == 5` and
`+0x28 == 1.0`, and opens every 32-byte record on a unit vector** - and those
three `(n, m, bytes)` triples are the same ones Pulse's `BEData.wad` carries
for the same three weapons. So the payload layout is a **two-title,
two-platform, two-endianness** result rather than a Pulse quirk, which lifts
the layout's confidence and is why the plan's step 4 is worth doing at all.

Two things follow for the setting:

- **2048's craft author no occluder.** Only weapons do. Its ship shadows come
  from the proximity/env system above, so `original` on 2048 is that system,
  not this class.
- **HD carries a stencil-volume path** - `LiveStencilShadow_vp`/`_fp` and
  `/shadow.stencilvolume` - beside its shadow maps. A stencil shadow volume is
  extruded from an occluder's silhouette **planes and edges**, which is exactly
  the shape `0x3c3`'s two record arrays have. **Confirmed on Pulse's own
  binary, 2026-09-03**: `Shadow_RenderOccluderVolume`
  (`0x089038c8`, [`shadow-occluder.md`](../ghidra/functions/psp-pulse-usa/shadow-occluder.md))
  reads exactly this payload and extrudes a silhouette-edge stencil volume
  from it - not a lineage argument any more, a runtime reader, at confidence
  84 (Probable: `DynamicShadowOccluder_RegisterClass` statically links class
  `0x3c3` to this function's own method table, byte for byte, but it is one
  binary's own internal consistency rather than cross-file or runtime
  corroboration).
- **Now traced on HD's own binary too, 2026-09-04**:
  [`shadow-stencilvolume.md`](../ghidra/functions/ps3-hdfury-eu/shadow-stencilvolume.md).
  The `LiveStencilShadow` technique is a real registered shader (three named
  constants: `worldViewProj`, `lightDirection`, `extrusionDistance` -
  `lightDirection` is new evidence that HD's version, unlike Pulse's, may take
  a light as input), and a per-model flag bit (`self+0xe4`, bit `0x2`) builds a
  path ending in the literal leaf `shadow.stencilvolume` (confidence 65 that
  the directory it joins into is fixed rather than per-model - see that
  page) and loads it through a hashed resource cache into an explicit
  vertex-buffer/index-buffer pair plus a computed bounding box - the same
  coarse shape as Pulse's `.vex` payload (leading counts, a geometry array, a
  bbox) but a genuinely different topology encoding (confidence 82 on the
  vertex/index split, closed by an exact arithmetic invariant between two
  independently-read allocator functions - see that page). **The draw call
  is found too**: a two-sided depth-fail stencil test over the extruded box
  volume (see below), colour-mask
  bracketed, its RSX register identities (stencil test/func/op, two-sided
  stencil, cull-face and colour-mask toggling) cross-checked against a local
  `rpcs3`'s own `gcm_enums.h` rather than assumed. **The record format is now
  byte-verified, 2026-09-04**: all 39 real `shadow.stencilvolume` files on
  the disc (one per `data/ships/<name>/`) decode with an identical header
  and reveal a fixed, unwelded six-face box (24 vertices, 108 indices - 12
  real face-quad triangles plus 24 degenerate, zero-area ones, checked
  across all 39 files), with only vertex positions varying per ship - the
  topology itself is byte-identical across every file (confidence 82 -> 92).
  This retracts an
  earlier reading of the min/max fields as a "bounding box": the offsets
  they actually reduce over are the vertex *normal*, not the position, per
  this closed layout. **The vertex shader is disassembled too, same day**:
  `LiveStencilShadow_vp` extrudes **only the vertices whose normal faces the
  light**: `DP3C` writes `dot(normal, lightDirection)` to the condition
  register and the `lightDirection * extrusionDistance` add is predicated
  `(GT.xxxx)` on it - a per-vertex silhouette extrusion of the unwelded box,
  the same construction as Pulse's runtime reader (confidence 84, disassembly
  with hash-confirmed parameter names). A first reading on 2026-09-04, made
  before `scripts/ps3-microcode.py` decoded vertex-program predication,
  called this a rigid shift of the whole box; retracted 2026-09-14 on
  `shadow-stencilvolume.md`. Checked directly against both draw functions:
  neither re-uploads a different `extrusionDistance` between the two stencil
  passes - one extruded volume serves both.
  See [`shadow-stencilvolume.md`](../ghidra/functions/ps3-hdfury-eu/shadow-stencilvolume.md)
  for the full numbers.

**What these string comparisons do and do not prove.** A name in a binary is
strong evidence the code path exists and near-conclusive that an absent one
does not, given all four of HD's job names and all seven of its shadow samplers
are missing together rather than singly. It is *not* evidence about what runs
in a race - dead code keeps its strings. Confidence: **80** that 2048 does not
use HD's shadow-map pipeline, **70** that it draws a track-proximity ship
shadow, **75** that it authors a dedicated shadow-light direction.

## Why 2048 reads better than HD on weaker hardware

Raised from play rather than from the disc, and worth answering here because it
decides whether `mapped` is a promotion or a downgrade on either title. The
short answer: **it is not that 2048 bakes more, and it is not the shadows
alone. 2048 bakes *uniformly and directionally*, and spends nothing on a
runtime light rig.**

**The obvious explanation is wrong.** Measured across every archive on both
titles:

| | lightmap entries | total |
| --- | ---: | ---: |
| Wipeout HD / Fury | 793 | **925.2 MiB** |
| Wipeout 2048 | 941 | **867.1 MiB** |

*(Counted on filenames ending `-lmap.gtf`/`-lmap.gxt`. A substring match on
`lmap` is wrong and inflates both sides - `NormalMap.gxt` contains it.)*

HD bakes *more* bytes than 2048 does. So "2048 prebakes and HD does not" is not
the difference - both bake heavily, and HD slightly harder.

**What differs is coverage and kind.**

- **2048's baked lighting is one system with a name, and it ships a full
  technique ladder.** Recovered verbatim from the executable's technique table:

  ```text
  Ambient  ShadowColour  DepthOnly  DirectionalNoGamma
  Directional                     {,VL1,VL2,VL4,VL6}
  DirectionalIBL                  {,VL1,VL2,VL4,VL6}
  DirectionalIBLOcclusion         {,VL1,VL2,VL4,VL6}
  DirectionalNovaVertex           {,VL1,VL2,VL4,VL6}
  DirectionalNovaTexture          {,VL1,VL2,VL4,VL6}
  DirectionalNovaTextureNoShadow  {,VL1,VL2,VL4,VL6}
  NovaShipOcclusion
  ```

  Two things fall straight out of the ladder's *shape*. **Shadowing is an axis
  of the lightmapped path only** - `DirectionalNovaTextureNoShadow` exists and
  there is no `DirectionalNovaVertexNoShadow`, so the shadow term rides with
  the lightmap, not with vertex colours. And **`ShadowColour` is a technique in
  its own right**, which is what a shadow-compositing pass looks like.
  2048 also carries image-based lighting (`DirectionalIBL`) and an occlusion
  variant of it, and four vertex-blend techniques (`wo.VBE.LocalTransform`,
  `StaticTransform`, `StaticQuake`, `Skinning`).
- **HD has no Nova at all** - zero occurrences in its executable - and its own
  coverage is uneven where 2048's is not. This project already measured HD's
  attribute census: of 983 chunks, **327 declare `lightmapUV` and no colour
  set, 351 the reverse, 0 both, and 305 neither**. Roughly a third of HD's
  geometry carries no baked lighting of any kind and falls back to flat
  ambient.
- **The bake is not richer per texel, and "Directional" does not mean a
  directional basis.** A Nova lightmap and an Ile lightmap for the same circuit
  are the *same texture*: 1024x1024 BC3 with a full mip chain, and the byte
  counts close exactly - HD's `ile_mesh_combine-lmap.gtf` declares **1,398,128**
  bytes against a computed 11-level chain of 1,398,128, and 2048's
  `nova_mesh_combine_track_1-lmap.gxt` declares **1,398,096** against a 9-level
  chain (stopping at 4x4) of 1,398,096. Same format, same resolution, same
  channel count. So `Directional` in `DirectionalNovaTexture` names the *light
  type* in the technique, not a radiosity-normal basis - an earlier reading of
  this page said otherwise and was wrong.
- **HD spends the difference at runtime, and 2048 does not have that spend at
  all.** `Lighting.Enable dynamic lights`, `Lighting.Enable spu vertex lights`,
  `Lighting.Debug.Draw light volumes`, `Lighting.Debug.Draw spu light volumes`,
  `Lighting.Debug.Stall for spu lights`, `Lighting.Spotlight colour scale` are
  all HD-only. 2048 has no dynamic light rig in its vocabulary whatsoever.

**And on the shared circuits 2048 bakes substantially *less*.** The thirteen
ported HD/Fury circuits make this a controlled comparison - same geometry, two
pipelines - and 2048 ships **0.65x** HD's lightmap bytes across the twelve that
pair up cleanly: 556 textures and 569.8 MiB against 759 and 880.5 MiB. Per
circuit it ranges from 1.30x (`Vineta_K`) down to **0.19x** (`tech_de_ra`) and
0.35x (`talons_junction`).

So the trade is the one a weaker machine should make, and it is sharper than
"bake more": 2048 gets its look from **fewer lightmap bytes over more uniform
coverage**, with a technique ladder that lights every surface class, and keeps
only a track-proximity ship shadow and a precomputed environment-shadow set at
runtime. HD throws more lightmap data at the problem, leaves roughly a third of
its geometry outside the bake entirely, and makes the difference up with a
real-time rig a PS3 has to afford every frame.

**Two caveats, because neither is measured here.** *Per pixel, 2048's hardware
is not obviously weaker*: it targets 30 Hz at 960x544 against HD's 60 Hz at
1280x720, which is roughly three and a half times the GPU time per pixel -
platform knowledge, not a finding from these discs. And art direction is not
controlled for at all. This section explains a mechanism the binaries do show;
it does not prove the mechanism is what a player notices.

**What this means for the setting.** `mapped` on 2048 would replace a uniform
directional bake plus authored shadows with a real-time cascade - almost
certainly a downgrade, and more clearly so than on HD. `original` stays the
default on both, and `mapped` is offered as a scope change on both, not a
quality tier. It also makes 2048, not HD, the title whose *lighting* is worth
copying if the enhanced-rendering flag ever backports one title's look onto
another.

## Ile and Nova: the DLC answers the migration question outright

**2048's DLC1 and DLC2 carry thirteen ported HD/Fury circuits, and every one of
them was re-baked.** That makes the ported content a controlled experiment -
same circuit, same geometry, two lighting systems - and the file names settle it
without a single byte being decoded.

| | lightmap file naming | material source flags |
| --- | --- | --- |
| HD / Fury | `ile_mesh_combine_*-lmap.gtf` | `IleLightmap`, `IleVertex` |
| 2048 | `nova_mesh_combine_*-lmap.gxt` | `DirectionalNovaTexture`, `DirectionalNovaVertex` |

**`Ile` and `Nova` are two generations of the same offline pipeline.** The
convention is otherwise identical - `<system>_mesh_combine_<part>-lmap.<ext>` -
and the two material flags map one to one: HD's `IleLightmap`/`IleVertex` is
2048's `DirectionalNovaTexture`/`DirectionalNovaVertex`, the same "baked into a
texture or baked into vertex colours" split this project already documented on
[`rcsmaterial.md`](../formats/rcsmaterial.md) without knowing what `Ile` named.

The migration was a replacement, not a port:

- **941 of 941** of 2048's lightmaps are `nova_`-named, the ported HD circuits
  included. **Not one HD lightmap survived** into 2048.
- **HD's executable contains no `nova` string; 2048's contains no `Ile`
  string.** The two systems do not coexist anywhere.
- Every ported circuit was baked **twice**, once per direction - `lmaps/` and
  `lmaps_reversed/` both present on all thirteen (for example `Sol_2` 16 and
  16, `Ubermall` 15 and 15, `modesto_heights` 35 and 35).
- What 2048 *did* keep from HD is asset-level, not lighting: `hdships/` liveries
  and normal maps, and the three weapon occluder hulls above, which are Pulse's
  rather than HD's.

**So the DLC did not inherit HD's look; it was relit.** That is the strongest
form of the previous section's argument, because the geometry is held constant:
whatever a player sees when a Wipeout HD circuit looks different in 2048 is the
lighting system, not the art.

Two things this does **not** establish. It does not say what Nova's basis
actually is - directional bakes range from a single dominant direction to a
full radiosity-normal basis, and only the `.gxt` payload plus the shader would
settle which. And it does not say the re-bake was an *improvement*: re-baking
was forced regardless, since the Vita cannot run HD's SPU light rig and the
texture format changed from `.gtf` to `.gxt` anyway. Confidence that Nova
replaced Ile wholesale: **90**. Confidence about what Nova computes: not
assessed, because nothing here read it.

## 2048 authors its shadow light per circuit, in plain text

`.EnvSettings` is a `"key"=value` text file, so this needs no decoding at all.
From `data/art/published/environments/altima/track.EnvSettings`:

```text
"Lighting.Sun direction"=-0.163048 0.557124 0.814265
"Lighting.Physical Sun direction"=-0.163048 0.300000 0.814265
"Lighting.ShadowLight direction"=-0.310000 0.450000 -0.850116
"Lighting.ShadowLight specular colour"=0.980000 0.910000 0.780000
"Lighting.ShadowLight diffuse nova scale"=0.300000
"Lighting.Ship shadow direction"=0.450000 0.600000 1.200000
"Lighting.Nova prelit scale bias power"=1.000000 0.000000 1.000000 0.000000
```

**Four independent direction vectors**, and on a native circuit all four
differ: the sun, a "physical" sun, a shadow light, and a ship-shadow direction.
The shadow direction is a deliberate artistic choice, not derived from the sun.
`Lighting.Ship shadow direction` is not unit length (1.415 here), so it carries
a magnitude as well as a direction.

**On a ported HD circuit it is a default.** `DLC1/environments/Anulpha_Pass`
sets `Ship shadow direction`, `Sun direction` and `Physical Sun direction` to
the *same* vector, `0.126447 0.982212 0.138820`. The ports got the key filled
in; the native circuits got it art-directed.

**The same circuit in HD has no shadow direction at all.** HD's
`/data/environments/15_anulpha_pass/track.envsettings` is 36 keys against
2048's 66 for the same circuit, and its `Lighting.*` block is about a runtime
rig - `Enable dynamic lights`, `Spotlight colour scale`, `Ambient false
direction`, `Prelit ambient colour scale`/`power`. There is no shadow key in
it, because HD's shadows come out of the shadow-map jobs rather than off an
authored vector. 2048 adds, among the extra thirty: a shadow light, twelve
numbered fog regions against HD's single global fog, and an exposure triple
(`ExposureScale`/`Max`/`Speed`).

**So the Pulse problem does not exist on 2048.** Its `original` tier has an
authored light direction per circuit, sitting in a text file this project can
already read - the one title where the shadow's direction requires neither an
invention nor a decode.

## Omega's `original` was tried with HD's mechanism: it draws, and it is not Omega's own

2026-10-19, `omega-pink-road-sun`. With the circuit's sun now read whole
([sun-intensity.md](../ghidra/functions/ps4-omega-eu/sun-intensity.md)), Altima
on Omega under `--shadows original` draws HD's coverage map: a craft-shaped
shadow lands on the road, away from the sun (stills at
`--camera-pose 345.6,13.9,114.9,-0.62,-0.78,0,0,1,0`, tick 300, against `off`).
The track is `ShadowReceiver::Both` and the craft cast without any HD material
flag, because the receiver is the track pipeline and not a per-material
variant. **That is this project's mechanism on Omega's data, not Omega's own, so
`Title::original_shadows` stays `Unbuilt` and the default stays `off`.** Why:

- **Omega's executable has none of HD's names.** `Job RenderModelShadowMaps`,
  `ShadowToAlpha`, `RenderModelShadowsOnTrack` return no string match in
  `/omega/eboot-ps4-omega-eu.bin`; `Dynamic Shadow Occluder` is there (Pulse's class
  table, `0x018336e4`) and no Omega craft authors one.
- **The files author a different set of keys**, 2048's: `Lighting.ShadowLight
  direction` (Altima `-0.8 0.1 -1`), `ShadowLight specular power scale`, `Ship diffuse
  brightness (shadow)`, `Debug.Draw Ship Shadows`, `Debug.Draw Ship Env Shadows`.
  Our tier projects along the circuit's sun, which is HD's law, not read for Omega.
- 2048's own mechanism (proximity and environment shadows) is the closer lineage and is
  unread.

Next step, if it is wanted on by default anyway: that is a **chosen**
default (HD's map along Omega's sun), to be labelled so, not a `Built`. Reading
what `Debug.Draw Ship Env Shadows` gates in the executable is the measured route.

## 2048's and Omega's `original`: the mechanism read; 2048 `Built` since 2026-12-08, Omega `Unbuilt`

**2048 is `Built` since 2026-12-08** (`2048-occl-box-fit`, approved). What `original` draws there: the
road's sun-occlusion atlas read by the hull alone (`HullShade::RoadMask`, the original's mechanism,
[ship-shadows.md](../ghidra/functions/vita-2048-eu-v104/ship-shadows.md), "Does 2048 shade its hull from a per-craft
map?"), with the original's draw set and order, plus the per-craft coverage map on the road that every title's
`original` runs. **That road map is HD's mechanism, not 2048's own** (chosen, not measured: 2048's own craft map is cast
along `Ship shadow direction` and not built, below; ours reads stronger than the original on the road, `ship-shadows.md`,
"What `--shadows original` already draws on 2048"), so the default carries it too. Over the 15 non-Zone pairs the hull window's mean error is 6.5 grey under `original` against 8.2 under
`off` (same page, "Which sub-meshes the pass draws"). A fresh profile, or one with no `shadows` key, starts on
`original`; an existing profile keeps the `shadows` value it saved (the game writes every key on load, so an install
that ran before keeps `off` until the player picks `original`). Omega stays `Unbuilt` (below). The rest of this
section is the 2026-10-19 reading, kept as it was.

2026-10-19, `omega-2048-original-shadows`. Evidence:
[ship-shadows.md](../ghidra/functions/vita-2048-eu-v104/ship-shadows.md).
`Title::original_shadows` stays `Unbuilt` on both titles, so `off` stays the
default there; the rest of this section is what was learned and what blocks it.

- **2048 runs two shadow passes in every race, and no circuit switches either
  off** (confidence 85-90). `Lighting.Debug.Draw Ship Shadows` (`+0x4a4`) and
  `Draw Ship Env Shadows` (`+0x4a5`) both default to 1; the ten base circuits'
  `.EnvSettings` author neither; a Vita3K guest read in a Metro Park race returned
  `01 01`.
- **The craft's map is cast along `Lighting.Ship shadow direction`, not along
  `ShadowLight`** (confidence 80). This corrects the lane brief and the Omega
  section above, which named `ShadowLight`: `ShadowLight direction` is a shading
  uniform (`shadowLightDirection`) and neither pass reads it. The vector's length
  is discarded (altima authors `0.45 0.6 1.2`). The map is one orthographic map
  fitted to the camera frustum out to 60 units, bound as `shadowMap` and
  `occlusionMap`, with one matrix for both (confidence 65): a different projection
  from this project's per-craft atlas, so `Fit::craft` along the ship-shadow vector
  would be this project's own and must not be called `original`.
- **The receiver reads as a depth compare** (confidence 70, from two Vita3K
  `.dsm` logs), not a coverage lookup, which revises the "not a depth map" reading
  above and in [gxp.md](../formats/gxp.md). One branch of its select is the literal
  1.0 and the other is a per-vertex interpolant, so **how dark is not read** and no
  strength is claimed.
- **The second pass is the other direction**: track pieces beside the craft are
  drawn from the sun into a map of the craft's own (confidence 62), so they shade
  the craft, not the road. Not traced further.
- **Vita3K shows no craft shadow from this pass.** With `Ship shadow direction`
  confirmed live (the guest holds park's authored vector), writing four vectors
  (the authored one, a long sideways `(1, 0.25, 0)` and its mirror, and straight
  down) with the gate on and off changed nothing in six stills on the sunlit
  grid. That is a blocker of its own: either Vita3K does not render the depth-compared
  map or the pass does not reach the road in that view, and nothing yet separates
  them. No still confirms the mechanism, so there is no `Built`, and no strength
  was measured.
- **Omega: checked, differs** (confidence 75). It has none of 2048's two debug
  keys or `Ship shadow direction`; it has `shadowCoeffs`, `CastShipShadows`,
  `CastNoShipShadows` and `Ship diffuse brightness (shadow)`, which 2048 lacks.
  Its cast axis is the sun: see [Omega's own `S`](#omegas-own-s-read-and-measured-live-2026-11-20-omega-shadow-map).
  Omega is not built on 2048's reading.

## Omega's own `S`, read and measured live (2026-11-20, `omega-shadow-map`)

Evidence: [track-shadow.md](../ghidra/functions/ps4-omega-eu/track-shadow.md) (1.07 addresses, live knockouts on the native
port). This settles the "unrecovered cast axis" above and replaces the 2026-10-19 reading that Omega's axis was unread.

- **Cast axis: `normalize(Lighting.Sun direction)`** (confidence 90): static data flow from the key's registration to the light
  basis, and live the light view's forward column equals `liveLighting0direction` to four digits on Capital Reach. Not
  `ShadowLight direction` (a shading uniform, as on 2048) and not a ship-shadow vector (Omega has none).
- **Fit: three orthographic cascades** (confidence 80) by camera-view depth `[0.5, 38.9]`, `[34.1, 110.9]`, `[101.3, 254.9]`,
  each fitted to the light-space bounds of the caster spheres in its band, the light eye 300 units up `D` from the camera. A
  caster's sphere is first pushed `clamp(2.5 / |D.y|, 4, 8)` down the light (confidence 85).
- **Encoding: an exponential shadow map** (exponent 80; confidence 70) read as
  `S = min(1, pcf(shadowMap) * exp2(clamp(c0 + c1 z, -80, 0)))` with `shadowCoeffs`' fourth row (confidence 85).
- **How dark: the receiver's sun term goes entirely** (confidence 80). `S` multiplies the sun diffuse and the sun lobe and
  nothing else; inside a craft's shadow on Metro Park's grid the frame equals the frame with `S` forced to 0 (0.85 to 1.04 of the
  sun term, five shadows). The prelit (Nova) and ambient terms stay.
- **Receivers**: the tarmac and brick roads, the grass, and the hull (the hull's `shadow` weight in
  [hull-tone.md](../ghidra/functions/ps4-omega-eu/hull-tone.md)).
- **Casters**: model instances flagged at `+0x110` bit 1 and a second, gated list; on both grids only craft shadows were seen
  (confidence 55 for the set).

**What it means for the pairs.** On Capital Reach's grid no map shadow is visible (`S = 1` moves no region past frame noise in
two boots): the sun reaches the road only in the baked `LM.a` streaks, and no craft stands in one. **Capital Reach's whole-frame
gap is not `S`.** On Metro Park's grid every craft on the sunlit brick and grass casts one.

**Why `Title::original_shadows` stays `Unbuilt` on Omega.** This project's coverage mode already applies Omega's receiver law
(`shadowed()` removes the surface's own sun share, `sun_removed`, where `SunTerms::known`), and its craft maps are fitted along the
circuit's `light.direction`, which is Omega's axis. Rendered with `--shadows original`, Metro Park's player shadow on the left
grass lands where the original's does, and the other craft's shadows fall on the same side with the same elongation (offset by
the grid poses, which differ between ours and the original). But the same tier turns on HD's per-craft **sun-occlusion and
self-shadow passes** (`render_sun_occlusion`, gated on an authored sun and no occluder hulls), and on Omega they darken the
player's hull: its box (`730x560+600+520`) is 114.3 under `off` and 91.9 under `original`, a 22.4 grey drop, where the
original's same box does not respond to `S = 1` (106.1 on, 104.4 knocked out; 80.0 with `S = 0`, so the hull does receive `S`,
and `S` is 1 there on the grid). Against the adopted original frame the hull box's mean absolute grey improves 45.56 to 34.66
(bias +9.2 to -13.1), but that is ours' known hull excess ([hull-tone.md](../ghidra/functions/ps4-omega-eu/hull-tone.md))
cancelled by a darkening the original does not apply, not a matched shadow. Omega's hull reads `S` from the same cascades, not
HD's road mask. Scored on the original's shadow mask (Metro Park, hull excluded, ours `off` then `original`): mean absolute grey
43.85 to 42.57, bias -1.04 to -7.99 (the mask is from a second boot of the port, whole-frame MAE 13.2 against the adopted frame).
That the receiver law holds on each Omega material is read from the shader (`SunTerms::known` is set on the generic combine), not
checked per draw: Metro Park's brick, its conditional-blender grass and the tarmac may each fall back to the `MAP_STRENGTH`
multiply.

**The compare page already draws `original` on Omega.** `scripts/compare-environment.toml` writes `shadows = "original"` into
ours' settings file for every platform. The build that made the adopted Omega pairs drew the coverage tier and HD's hull sun
occlusion. Metro Park's adopted frame matched a `--shadows original` render of that build on the hull box, 91.5 against 91.9.
The left-grass shadow matched too, 68.6 against 68.8. `off` reads 114.3 and 84.4. Under `original`, Omega's hull now takes the
circuit-shade map instead (below). This change does not re-make the pairs. Flipping `Title::original_shadows` changes the
player's default only and moves no pair. Building `original` on Omega properly has two parts. The first is scoping the
sun-occlusion pass off by title data, which **will** move the Omega pairs, the hull first. The second is reading the second
caster list. Until then the default stays `off`.

**Omega's hull shade: built (2026-11-27, lane `hull-shadow-wire`).** `Title::hull_shade` on Omega is
`HullShade::CircuitAndSelf { reach: 755.0 }`. Under `--shadows original` each craft's hull compares against a depth map of its own, with nine taps. The map
holds the circuit's pieces near the craft and the craft. It is orthographic along the sun and reaches 755 units toward it. This
replaces HD's road mask times the craft's map for the hull on Omega. The numbers, the chosen values and the open items are in
[track-shadow.md](../ghidra/functions/ps4-omega-eu/track-shadow.md), "Wired: Omega's hull takes the shade of the circuit".
Chosen, not measured: the box (7 units each way) and the far plane 7 units past the craft. The original's far plane is at the
craft, and its exact offset is unread. Also chosen, not measured: the no-cull cast, the rule that transparent draws do not cast,
solid cutouts and the bias `0.0001`. The craft casts with no face culling on this path too. That is chosen, not measured. With
its front faces culled, ours' housing bay on slot 8 had less shade than the original's. With no culling, all five slot 8 boxes
agree with the original ([track-shadow.md](../ghidra/functions/ps4-omega-eu/track-shadow.md), "The craft's own faces in the
map").

**What is still not built on Omega.** The road's `S` is not built: the road keeps the earlier path. The default stays
`off`, so a player sees no change until the default is flipped. The `mapped` tier and every other title keep the earlier
path. The compare page draws `original` on Omega, so the adopted Omega pairs move: the hull first.

**2048: checked, differs.** 2048 casts along `Ship shadow direction` into one map out to 60 units; Omega along the sun into
three exponential cascades out to 254.9.

**2048's craft maps are cast along `Ship shadow direction` since 2026-12-07** (`Assets::ship_axis`), the receiver law is read
(`S` scales the sun diffuse and lobe only), and so is the strength: the casters draw black (`ShadowColour`) into a target
cleared to white, so in shadow `S = 0` and the sun term is gone, with no residual (75). Ours already draws that on the 2048
road through `shadowed`'s sun subtraction, not `MAP_STRENGTH` (measured 2026-12-07: the multiply's constant does not reach the
Empire Climb frame, and the shadow ahead of the player is within 2 per cent of the original's in its core): [ship-shadows.md](../ghidra/functions/vita-2048-eu-v104/ship-shadows.md), "What the caster pass writes".
Omega's files author no such key.

## Pushing it further, and what it is actually blocked on

The `mapped` tier - a two-layer cascaded shadow map, everything casts, everything
receives - is this project's own enhancement and not a recovery, so it belongs
behind the same opt-in that any backported effect does, and its doc must say so
the way `BoostFovKick` and `MotionBlur` already say it of themselves.

**Ray tracing is a documented future tier with no enum variant**, blocked on
three things in this order:

1. **A light to trace against.** Pulse has none: `DirectionalLight` is a
   converged negative with no reader and no `GU_LIGHT0..3` slot ever enabled,
   `AmbientLight`'s colour never reaches the render path, `PointLight` is never
   registered, and `Dynamic Point Light` is authored zero times. **HD and 2048
   both have one** - HD a sun in `.envsettings`, 2048 a `ShadowLight` with its
   own direction authored specifically for ship shadows - so those two are
   where a traced shadow has a defensible direction rather than an invented
   one, and Pulse is where it would have to be invented.
2. **Acceleration structures in wgpu.** Ray queries are experimental and
   effectively Vulkan-only, so a variant would be absent on most adapters -
   exactly the failure `Msaa` documents for a `2x` level, where a pipeline
   built at an unsupported sample count fails device validation rather than
   degrading.
3. **A reason.** The cheaper win on the same infrastructure is ray-queried
   *contact* shadows layered on top of `mapped`, not a full traced pass.

Until all three move, this stays a paragraph and not a row.

## The plan, in order

Each step is a landing that can be reviewed on its own.

1. **Make the census durable - done, 2026-09-02.**
   [`shadow_occluder_ground_truth.rs`](../../crates/vex/tests/shadow_occluder_ground_truth.rs),
   four `#[ignore]`d tests on the model of
   [`skycube_ground_truth.rs`](../../crates/vex/tests/skycube_ground_truth.rs),
   pinning the counts above, the `0x50 + 32n + 16m` closure on 129/129, the two
   constants, the unit-vector record heads, the 97/129 padded box, the 119/10
   split and Pure's two classes. Every number on this page is asserted there, so the
   design below rests on something `just test-data` can re-check rather than on
   a survey nobody can reproduce.
2. **The setting, with only `off` and `blob` live - done, 2026-09-04.**
   [`crates/display/src/display/shadows.rs`](../../crates/display/src/display/shadows.rs),
   its own file from the start since `display.rs` is already why
   `reconstruction.rs` and `motion_blur.rs` were split out; tests in
   `display/tests.rs` naming `original` and `mapped` as values that must
   *not* parse, so whoever lands one deletes their line beside a new variant.
   The key lives in `[render_profiles.<title> (<platform>)]` rather than flat
   in `[graphics]`, for both of that table's reasons: a quad per craft on a
   grid of eight is render cost, and what a value *means* is per (title,
   platform). The
   GRAPHICS row landed with step 3 rather than with this step - a row for
   infrastructure that is not there is worse than no row (ADR-0013) - and
   `--shadows` was the override in between.
3. **`blob` - done, 2026-09-04.** [`oag_render::shadow`](../../crates/render/src/shadow.rs)
   draws a ground-aligned quad per craft;
   [`oag_raceplay::shadow`](../../crates/raceplay/src/shadow.rs) places it,
   casting along the craft's **own** down axis (not world gravity, so a
   magstrip and an inverted section work) against the circuit's own collision
   geometry, filtered to `Floor`/`MagFloor` so a craft beside a barrier does
   not get its shadow up the wall. Blended `SrcAlpha`/`OneMinusSrcAlpha` over
   black, which is `dst * (1 - a)`; depth-tested and not depth-writing; drawn
   after the track and the pads and before the hulls.

   **The silhouette is the disc's where the disc has one.** All nine of HD's
   `ambient_shadow.gtf` load and draw, and the polarity is *measured* rather
   than assumed - decoded, the corner texel is 0 and the craft's own outline
   runs to 212 of 255, so the stored byte is coverage and the shader reads the
   red channel (the descriptor's `remap` broadcasts it there and forces alpha
   opaque, so reading `.a` would draw a full-strength rectangle). Every other
   title gets `Silhouette::falloff`, which is ours, reported per slot in the
   load report, and is why `blob` is never a default.

   **What is ours besides the falloff, each said where it is written**: the
   height fade and its `FADE_REACH`, the `LIFT` off the surface, and where in
   the frame the quad is drawn - the original's own draw-order key has no
   layer for a blob, because no title in the lineage draws one.

   **The fade's first cut was wrong in a way only a capture showed.** Faded
   linearly from the ground, a craft resting at its own ride height came out
   at strength `0.030`: uploaded, drawn, and invisible - 5,262 pixels changed
   by a maximum of 2. The fade is full strength up to the craft's own hover
   target and only falls off above it.

   **Diffed `off` against `blob` on four titles**, at a matched camera pose
   each, so the tier is measured drawing rather than assumed to: Pulse PSP
   8,595 pixels changed at a worst delta of 43, Pulse PS2 4,637 at 75, Pure
   16,924 at 166, HD/Fury 25,022 at 77. 2048 does not race yet. **Every
   judgement about how it *looks* is from a headless capture** - the fade's
   shape, the falloff's darkness and `LIFT`'s size are all ours, and none has
   been seen in a window.
4. ~~**Decode the occluder's two record arrays**~~ - **done 2026-09-02**: they
   are `n` planes and `m` vertices, above. ~~What is left of this step is the
   **runtime reader in Ghidra**~~ - **done 2026-09-03**:
   `Shadow_RenderOccluderVolume` (`0x089038c8`, confidence 84,
   [`shadow-occluder.md`](../ghidra/functions/psp-pulse-usa/shadow-occluder.md))
   reads the same `n`/`m`/bbox fields this payload decode pinned, derives its
   projection direction from the occluder's **own local axis**, transformed
   by its own world matrix - not from any light - and extrudes a stencil
   shadow volume. It is also the craft's own drop-shadow renderer
   (`exhaust.md`'s `g_craft_scale` finding was the same function from a
   different angle). **The static link from vex class `0x3c3` to this
   function's method table is also traced now**:
   `DynamicShadowOccluder_RegisterClass` (`0x0890446c`, confidence 84) passes
   `0x3c3` to `Vex_RegisterClass` and installs the method table whose byte
   offset `+0x44` holds `Shadow_RenderOccluderVolume`'s address, exactly -
   not a fixed-stride "slot", since two other classes' own tables checked
   the same way sit at deltas that aren't multiples of any common stride.
   Both cap at confidence 84 (Probable): the chain is unambiguous but is one
   binary's own internal consistency, not corroboration across files or a
   runtime trace. Step 4 is fully closed either way; only a runtime trace
   would move it higher, and it is optional polish rather than a blocker on
   step 5.
5. **`original`, per title. Pulse landed 2026-09-04; the rest have not.**
   A craft's own `Dynamic Shadow Occluder` hull, its silhouette taken against
   `oag_pulse::shadow::AUTHORED_AXIS` in the hull's own space, projected along
   that axis through the craft's world matrix onto the surface the craft's
   downward cast found, and fanned into triangles - `oag_render::shadow`'s
   `Cast` and `hull_triangles`.

   **What this shares with the original and what it does not.**
   `Shadow_RenderOccluderVolume` extrudes a stencil volume from the same
   silhouette; this rasterizes that volume's *ground cap* directly. For an
   attached occluder - which every craft hull is - the original's own far cap
   is a ground plane too: it reads a height off the parent and divides by the
   direction's vertical component rather than casting a ray, so the polygon is
   the same one. **What it loses is shadowing on anything that is not that
   plane**: a craft passing under a bridge does not darken the bridge, and one
   craft does not shadow another.

   **Two bugs on the way to it, both of which still drew a plausible dark
   shape** - which is why the check that landed with them is a *shape*
   comparison and not a "something was drawn" one:

   - The fill was fanned from the ring's centroid. A craft's silhouette is not
     convex (53 of the disc's 129 hulls are concave, the worst by 1.6 times its
     own scale), so the fan produced overlapping and inverted triangles: a
     22-edge ring enclosing 27 square units drew as a crumpled star. Ear
     clipping fills it once, and the filled area now equals the ring's exactly
     (26.96 against 26.96 on Assegai's).
   - The hull was projected in the payload's own space. A `.vex` node's
     vertices are in the space of whatever `Transform` nodes enclose it, and
     `vex::world_transforms` composes that chain - `Occluder::placed` bakes it.
     On Pulse's craft that chain happens to be the identity, so this one cost
     nothing visible; it would have cost everything on a model where it is not.

   The assertion that now guards both: the shadow hull's plan-view footprint
   against the craft mesh's own, rasterized into one grid -
   **covers 93 % of the ship and spills 4 % beyond it**
   (`the_shadow_hull_is_the_shape_of_the_ship_it_belongs_to`). The hull *is* a
   simplified ship: same wingspan, same taper, same forked tail.

   **The darkness is the original's (2026-10-21, `pulse-zone-render`).**
   `HULL_DARKNESS` was `0.35`, "picked to read as a shadow". A GE dump of the
   original's Moa Therma Zone frame (`scripts/psp-ge-dump.py`) shows the pass:
   two colour-masked stencil-volume draws (`Shadow_RenderOccluderVolume`, ops
   `0x400`/`0x500`, 456 vertices apiece) and then a clip-space wipe quad, test
   `0xff0406`, blending `src * 0x60 + dst * 0x9f` (`BLENDMODE` `0xaa`,
   `BLENDFIXEDA` `0x606060`, `BLENDFIXEDB` `0x9f9f9f`) with a black source: the
   marked pixels keep `159/255`, so the constant is `1 - 159/255` = `0.3765`.
   Same frame, same finding: **the original runs the whole shadow pass in
   Zone** (the attached occluder is called every frame, `parent+0x94->+0x2f8`
   reading 1.6 to 2.1 live). Its picture shows no dark polygon under the craft,
   most likely because the plume and bloom there are white (a mid-race Talon's
   frame shows none either); the dump proves the wipe ran, not which pixels it
   marked, and ours with shadows off matches the frame better. Zone does not turn
   the shadow off.

   **The wipe is read in the executable too (2026-11-17).** `Shadow_DrawWipe`
   (`0x08922ea4`, confidence 88) multiplies the float `0.38` by 255, truncates
   to `96` and blends black by it; the PS2 build has the same function and
   float. A second wipe at half that strength runs in a later layer when a
   counter the ghost mesh code increments is non-zero (a ghost's shadow,
   hypothesis at confidence 55, not drawn here), and the unused `shadow` node
   overrides the darkness as well as the direction:
   [`shadow-wipe.md`](../ghidra/functions/psp-pulse-usa/shadow-wipe.md).

   **HD landed 2026-09-04 too, and its mechanism is a different one.** 2048:
   the `track_proximity_shadow` pair plus the precomputed environment shadows,
   with the shadow direction read straight out of `.EnvSettings`. Pure:
   absence, reported - and now with evidence on the *direction* too, since the
   three immediates that make Pulse's axis appear in neither Pure build.
   (Both halves were wrong: Pure's ids differ and it writes the same three
   immediates. See "Pure's craft".)

### HD's `original` is a coverage map, and the microcode is what says so

The obvious reading of "shadow map" is a depth buffer compared against an
interpolated reference. **HD does not do that**, and the receiving side settles
it rather than either job's name. `talons_junction/track_surface.rcsmaterial`
block #9, disassembled with
[`scripts/ps3-microcode.py`](../../scripts/ps3-microcode.py):

```text
@0x18  TXP R1.x, f[TC0] unit2            <- shadowMapTex (0x730df9ee), projected
@0x19  ADD H0.w, -R1.xxxx, {0, 0, 0, 1}  <- H0.w = 1 - shadow
@0x1b  MAD H0.xyz, R0.xxxx, R2, {fog}    END
```

One channel, sampled projectively, used directly. **Nothing in the block
compares anything against anything**, which this page took to mean the texture
holds shadow *coverage* and not depth - and that is why `oag_render::shadow::map`
renders casters as flat coverage into an `R8Unorm` target with no depth
attachment, no bias and no comparison sampler.

**Corrected 2026-09-21, and the renderer's choice survives it.** The caster
job binds the map as its *depth* target with the colour mask fully off
(`Rsx_SetRenderTargets` with the record in the depth slot, then
`Rsx_SetColorMask(0,0,0,0)` / `Rsx_SetDepthMask(1)`, front faces culled) -
[`ship-sun-occlusion.md`](../ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md).
So the map is depth, and the absent compare instruction is the RSX doing the
comparison inside the depth-texture sample. For a map that only ever holds
one ship, sampled by a road that is always below it, "compared depth" and
"coverage" give the same answer at every texel, which is why the coverage
target stays: it is the cheaper equivalent, not a different picture. Where the
two would differ - a hull sampling its *own* map for self-shadowing - this
project does not draw, and says so below.

| | The original's | This project's |
| --- | --- | --- |
| what the map holds | depth, rendered colour-masked-off and compared by the sampler ([`ship-sun-occlusion.md`](../ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md)) | coverage, which is equivalent for a road under a craft |
| who casts | models (`Job RenderModelShadowMaps`) | the craft |
| who receives | the track surface, whose material declares `shadowMapTex` | the same, as a per-model pipeline constant |
| the projection | `shadowMatrix`: **one orthographic map per ship**, looking from 70 units up `Lighting.Sun direction` at the ship, fitted to the ship's own bbox, near 1 / far 140 - read on 2026-09-11, [`shadow-model-maps.md`](../ghidra/functions/ps3-hdfury-eu/shadow-model-maps.md) | **the same, per craft** (2026-10-15): `Fit::craft`, 70 up the sun at the craft, near 0 / far 140, the box 24 units across - the original's 6-unit fallback cube plus a margin of 6 that is ours (its bbox fit has no margin: 12-21 units across), shared with the sun-occlusion map as the original shares one matrix between a ship's maps. Each craft's box is snapped to whole texels of its own map (ours; the original does not). Near is 0 where the original's is 1: ours |
| the map's size | `shadowMapTexSize` = `(2/w, 2/h)` of **each ship's own map**, which is 512, 512, 256, 128, 64, 32, 32, 32 texels square by the ship's distance rank (the two nearest get 512), each fitted to the ship's own 12-21 unit box: 24-43 texels per world unit for the nearest two - **read 2026-10-15**, [`shadow-track-redraw.md`](../ghidra/functions/ps3-hdfury-eu/shadow-track-redraw.md); no shipped material reads the parameter | **the same sides by the same rank** (2026-10-15), in one 1024x768 atlas (613,376 texels of it in use, where the one 2048 map held 4,194,304): 21 texels per world unit for the two nearest craft (our box is 24 across, so 0.5-0.9 of the original's density), 11, 5, 2.7 and 1.3 below. What the rank is measured from is **chosen**, below. The atlas, its layout and the receiver's loop are ours |
| where `1 - shadow` lands | the fragment's **alpha**, which `ShadowToAlpha` names, consumed by `RenderModelShadowsOnTrack`'s accumulate half: the track chunks within 50 units of the ship redrawn inside the stencil volume under `SRC_ALPHA / ONE_MINUS_SRC_ALPHA` - found 2026-09-11 | the same blend, expressed on colour: `colour - coverage * sun`, because this renderer's alpha is the bloom's glow mask |
| how dark | **no constant**: the redraw's permutation word is `ShadowToAlpha` + the chunk's ambient source + `Spot0` and **never `Sun`** (16,554 shipped variants, none with `Sun`), so the colour it blends in is the road lit by ambient/lightmap alone, no sun and no specular, fogged - read 2026-10-15, confidence 82, [`shadow-track-redraw.md`](../ghidra/functions/ps3-hdfury-eu/shadow-track-redraw.md) | the same: `mesh`'s `shadowed` removes the sun's share of the lit colour in proportion to coverage. `MAP_STRENGTH` (0.5, ours) remains only for a scene with no authored light rig |

**The coverage map's size, measured 2026-10-15 (`SIZE` 2048 against 1024, same branch, same new fit).**
`scripts/bench-render.py run hd`, release builds, Intel Arrow Lake iGPU
(`VK_ICD_FILENAMES` intel), `taskset -c 0-5`, three interleaved rounds, one view at 1920x1080 and `2h` at
1280x800, 7,787 and 7,989 frames a run. The GPU scene pass, which samples the map on every track pixel,
is the stable column: **1080p `gpu_us` p50 3,600 / 3,647 / 3,531 us at 1024 against 3,590 / 3,525 / 3,695
at 2048** (means 3,593 and 3,603, +10 us); `2h` 2,946 / 3,775 / 3,181 against 2,908 / 2,941 / 2,924 (the
1024 outliers were runs at load 15-19 from other lanes). `frame_us` p50 moves by more between two runs of
one variant than between variants (1080p: 5,846 / 6,205 / 5,676 at 1024, 6,295 / 5,732 / 6,567 at 2048;
the lowest-load pair, rounds 1 and 2, read +0.45 ms and -0.11 ms), so **the cost of 2048 is not
distinguishable from noise**. The map pass itself is in no GPU column (the scene timer brackets the race
pass only); its work is a 4 MiB `R8Unorm` clear and eight craft drawn into it. A still at the grid
camera (`talons-grid-recheck/00`, 1920x1080) puts the two side by side: the player's shadow edge is
visibly stair-stepped at 1024 (about 6 texels per world unit) and clean at 2048 (about 12), the latter
the original's third ship, so **2048 stays**; a player would see 1024's edge on the nearest craft.

**Per-craft maps, 2026-10-15 (`craft-shadows`): the 2048 map above is gone.** The original draws one map per ship
and redraws the road once per ship through that ship's own map, and this renderer now does the same instead of
fitting one map to the grid. A craft far from the pack - which the one map smeared across a box as wide as the
gap - gets its own crisp shadow: with the pack driven off and the player left at the grid, the old shadow is a
blurred patch and the new one is the craft's outline (A/B: `oag-game --race --opponents --ticks 560` at the
`talons-grid-recheck/00` camera, 21,069 pixels differ, worst delta 77; at the grid itself, tick 0 and the same
camera, 5,766 pixels differ at a worst delta of 38 - the player's edge goes from 2-pixel steps to a clean one, the
shape and place unchanged).

- **Where the maps live** (ours): one `R8` atlas, 1024x768, one render pass with a viewport and scissor per
  craft, the squares laid out by rank in `shadow::map::RANK_SQUARES` (two 512 squares on top, the rest in a row
  below). Not eight textures or an array: an array's layers are one size, which would hold 8 x 512^2 and give back
  none of the saving, and the atlas keeps the mesh shader's binding 6 a plain `texture_2d`.
- **What the road does** (the original's law, ours in form): `shadow.wesl`'s `craft_shadow_coverage` projects the
  point through each craft's record (`Scene.craft_shadow`, a matrix and the atlas rectangle) and combines the
  samples as `1 - product(1 - c_i)`, which is what the original's sequential `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`
  redraws do. The coverage law (`colour - coverage * sun`) is untouched; only the coverage's source changed.
- **A craft's box is a slab, not a cylinder** (**chosen, not measured**): a point on the sun's side of the craft
  (further than the box's 6-unit half thickness) is lit, and one more than 50 units past it is lit - the original
  stores depth and compares it, and redraws only the track chunks within 50 units of the ship. A coverage map holds
  no depth, so without the first bound a tunnel roof above a craft would take its shadow.
- **What the rank is measured from** (**chosen, not measured**): the original ranks by squared distance to a vec4
  its job carries, the camera's eye at confidence 62 and only that. Here the rank is once per frame, not per view
  (a later view of a split reads what the first drew, as every other piece of camera-independent work does), from
  the nearest of this view's eye and, in a race with more than one person, every person's craft - so each seat's
  craft takes one of the two 512 squares. Ties go to the lower slot. `rank_by_distance` in
  `crates/raceplay/src/scene/frame/shadow.rs`.
- **Cost, measured 2026-10-15** (`scripts/bench-render.py run hd`, release, pinned `taskset -c 0-5`, interleaved,
  before = `main` at 957862c23, after = this branch's final shader; both builds carry a non-blocking GPU timestamp
  probe around the atlas pass that is **not committed**, so the scene pass and the frame are the bench's own columns
  and the shadow pass is the probe's). **Only runs that started at a load average of 5 or under are used**, pooled
  over every run of the same binary (the before binary is one build; two further `after` runs on the shader before
  its last two edits are listed apart, not pooled); `n` is the quiet runs of each. The other lanes' load moved a run
  by 4x when it landed, and the iGPU numbers spread by up to 17 % between quiet runs of one binary, so read the
  ranges, not the medians alone.

  | | scene pass `gpu_us` p50, median (range) | frame p50, median (range) | atlas pass, probe p50 |
  | --- | --- | --- | --- |
  | iGPU 1080p before (n=3) | 3,536 (3,484-3,634) | 6,124 (5,657-6,214) | 172 us |
  | iGPU 1080p after (n=1) | 3,722 | 5,896 | 171 us |
  | iGPU 1080p, after on the earlier shader (n=2) | 3,897 (3,841-3,953) | 6,564 (6,468-6,660) | |
  | iGPU 2h 1280x800 before (n=4) | 3,222 (2,852-3,335) | 6,690 (5,937-6,986) | 172 us |
  | iGPU 2h after (n=2) | 2,994 (2,992-2,996) | 6,092 (6,090-6,093) | 172 us |
  | NVIDIA 1080p before / after (n=2 / 2) | 2,109 (2,096-2,122) / 2,358 (2,356-2,360) | 3,359 (3,284-3,434) / 3,647 (3,637-3,658) | 64 / 58 us |
  | NVIDIA 2h before / after (n=2 / 2) | 1,421 (1,407-1,436) / 1,560 (1,510-1,611) | 3,210 (3,146-3,273) / 3,272 (3,248-3,297) | 55 / 49 us |

  Read: on the NVIDIA card the scene pass is **+250 us (about 12 %) at 1080p and +140 us (about 10 %) at 2h**, the
  ranges not overlapping; on the iGPU the 1080p scene pass is **+190 us** on the medians (the earlier shader +360) and
  the 2h figures are not resolved (the before runs span 2,852-3,335 and the after runs sit inside them). The atlas
  pass reads 171-172 us on the iGPU in every quiet run of both builds, **equal within the probe; the cause is not
  verified** (a fast clear with the same vertex work would give it, and so would a probe that does not resolve this
  pass), and 64 -> 58 and 55 -> 49 us on the NVIDIA card. The texel saving (4.2 M to 0.6 M) is therefore not what
  shows in the frame; what the change adds is the road's loop over the eight craft records. A sphere test ahead of the
  projection (below) took the iGPU's 1080p scene-pass delta from about +320 to about +190 us; sending the shader only
  the craft near the view is the further cut.
- **Trimming the loop was tried and did not help (2026-10-15, after merging `main`'s shared scene blocks).** Three
  variants, each byte-identical in pixels (grid, mid-race and 2-seat stills against the untrimmed build): (a) the CPU
  packs, per view, only the craft whose sphere meets the view frustum and the shader loops over that count; (b) the
  same with a constant trip count and a break; (c) a cylinder along the sun around each craft in place of the sphere.
  Interleaved, quiet runs, 1080p scene pass p50: RTX **2,361 / 2,373 / 2,350 us for (a)** against 2,366 / 2,414 /
  2,262 us untrimmed (no difference), **iGPU 3,946-4,192 us for (a) against 3,704-3,808 us untrimmed, worse**; (c) was
  within noise of the sphere on both (RTX 2,314 / 2,347 vs 2,326 / 2,302; iGPU 3,833 vs 3,843). A build with the
  loop returning at once (no craft shadow on the road at all) reads 1,862-1,984 us on the RTX, below `main`'s 2,109 us,
  so the road's shadow costs about 210 us on `main` and about 450 us here: the extra is not the number of craft
  tested (it did not move with the count) and not how tightly the test culls; it is in the loop's own per-pixel work
  or its code, and was not found. The branch keeps the sphere and the constant loop.
- **A cull sphere ahead of the projection** (`CRAFT_CULL_RADIUS` 56): a road point farther than that from a craft is
  skipped with one subtract and one dot. It holds the slab (52.8 at its corner), so no pixel changes (a still at the
  grid is byte-identical with and without it).
- **2048 and Omega: checked, differs / not checkable.** 2048's executable has none of HD's shadow-map jobs (the
  string census above) and Omega's has no readable strings, so there is no per-ship map there to port; both stayed
  `Unbuilt` then (2048 is `Built` since 2026-12-08 on its own hull mechanism, "2048's and Omega's `original`"). Their forced `--shadows original` (a developer flag, not a default) goes through the same coverage
  path and so now draws per-craft maps too - their default stills, Pulse's and Pure's are byte-identical before and
  after (`cmp`), and so are every title's `mapped`, `blob` and `off` tiers.
- **What did not change**: the hull's self-shadow and sun-occlusion maps read nothing from the coverage atlas, and
  their box is the one the coverage maps now take (`Fit::craft`), so they are byte-for-byte what they were
  (`self_shadow_map` and `sun_occlusion_map` green, unchanged). The `mapped` tier keeps its one depth map.

**Proved inert where it should be**: every pipeline binds the map and samples
it, so a Pulse capture is the guard - `original` on Pulse before and after this
landed is byte-identical, 0 pixels differing at threshold 0. On HD the same
comparison against `off` changes 1,289 pixels at a worst delta of 58.

The caster pass has one observable and it is not the frame: a shadow map is
consumed by a sampler inside another shader, so
[`shadow_map_coverage.rs`](../../crates/render/tests/shadow_map_coverage.rs)
renders one caster, reads the texels back, and asserts coverage at the centre,
clear texels at the border, the fitted edges within two texels, and that a
second pass with no casters clears it.

**A craft whose shadow cannot be in the picture is not drawn into the atlas** (2026-11-04, `lf`).
The receiver reads a square only within `CRAFT_CULL_RADIUS` (56 units) of its craft, so in a view of
one whole picture a craft whose sphere misses the frustum leaves its square clear: its record, its
rank and every other craft's square stay as they were (`CraftCaster::seen`, a tenth wider than the
reach for the camera's jitter, **chosen, not measured**). A split draws every craft, the frame's
work serving all its views. HD, Talon's Junction, tick 2,500, 1920x1080, Intel iGPU, 3 rounds, load
2 to 4: `shadow map atlas` 466 to 57 us; `Scene::render GPU` moves inside its noise. Pictures `cmp`
equal against the binary before on the nine title shots and at HD ticks 60, 300, 600, 1,800, 3,000
and 3,600. The Deck is not measured.

### HD's hull is a receiver too, of the road's own mask

Read 2026-09-21 -
[`ship-sun-occlusion.md`](../ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md).
Each ship record carries **two** maps in one sun-view box, and the second is
the one that answers "why does a craft driving into a painted shadow stay
lit": before `Job RenderShips` draws a hull it renders the track chunks
within 10 units of the sun's line through that craft, from the sun, through
the chunks' own `SunOcclusionLightmap` / `SunOcclusionVertex` technique - a
fragment program that writes nothing but `lightmap.a` (or the colour set's
fourth byte) - into a per-ship 256-texel-or-smaller map cleared to black. The hull's
`ShadowMap` variant then computes

```text
sun_gate = compare(own depth map) * occlusion(that map, blue channel)
colour   = albedo * vcol * (ambient + sun * N.L * sun_gate)
```

so a craft over a road the artists painted dark goes dark with the road, at
the same texel boundary, because the *same mask* is being sampled; and a
craft over nothing reads the clear value, which is black on most circuits
(white in Zone and on six named tracks).

**This project draws both halves.** The self-shadow half is
`oag_render::shadow::self_shadow`: a 512-texel `Depth32Float` layer per
craft - slot 0's depth map is 512 against its occlusion map's 256 in
`g_ShipMapSizes`, a ratio that is read even though the slot assignment is
not - holding the craft's own opaque ranges drawn front-face-culled through
the **same matrix** as its occlusion layer (owned by `occlusion::Maps` so the
two cannot drift), cleared to far, compared in `mesh.wgsl` by four
half-texel taps against `ndc.z - 0.001` - the bias and the four taps are
this project's, the RSX's one hardware-compared `TXP` being unread past the
instruction. Front-face culling is the original's `SET_CULL_FACE 0x404` and
here it is the right trade, unlike the `mapped` tier's: the caster is the
receiver, so every sunlit face compares against the hull's far side and a
wing's underside is still nearer the sun than the fuselage under it.
Measured on Talon's Junction at tick 4800, sun `[-0.78, 0.58, -0.24]`:
2,019 pixels darken, every one of them on the Feisar's own hull, by a ratio
from 0.16 to 0.999 (median 0.87) - the cockpit recess, the inner faces of
the engine pods, the underside by the nozzle - which is the across-the-hull
variation the occlusion tap alone could not give. At 256 texels it was
1,401 pixels, so the map's density is a third of that count and the sun's
own geometry is the rest: a flat hull under a 35-degree sun shadows little
of itself, and the gate's ceiling is item (e)'s 19 % either way.
`OAG_DUMP_SELF_SHADOW=<png>` writes the player's depth layer. One
deviation: a craft whose occlusion layer drew nothing names no layer and so
gets neither tap, where the original's hull always compares. Pulse PSP EU at
tick 2100 is byte-identical before and after.

The occlusion half is
`oag_render::shadow::occlusion`, which renders the same map - the track's draw calls
(opaque, cutout and transparent alike, as the original keys on lighting
family and not on blend) whose bounds come within 10 units of the sun line
through each craft, through a sun-view [`Fit`](../../crates/render/src/shadow/map.rs)
centred on that craft, 12 units wide (the original's fallback bbox cube
plus the coverage map's margin) and 70 deep either side (the original's
near 1 / far 140), writing `lightmap.a * sun_mask` (the two carriers
`mesh.wgsl` already multiplies as the road's own gate) **sRGB-encoded** (the original's map holds 61 where the
lightmap alpha is 12, read off RPCS3 on Talon's Junction, 2026-10-20: [`ship-sun-occlusion.md`](../ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md),
"Read live on RPCS3") over black into one
layer of an 8-layer `R8Unorm` array - and `mesh.wgsl` gates the hull's sun
term, diffuse and specular, by a projective sample of its layer.
`OAG_DUMP_SUN_OCCLUSION=<png>` beside `--screenshot` writes the player's
layer out, which is how this was checked: Talon's Junction reads 12/255
under the craft in the grid-start tunnel (tick 2100) and 245/255 on the
glass floor (tick 4800). **How dark the hull then goes is bounded by how
much of its light the sun is on this side**: with the gate forced to zero
the Feisar hull at tick 4800 loses only 19 % of its brightness, so a craft
in a tunnel reads darker but not dark - that is the scene-calibration
question `HANDOVER.md`'s "frame too bright" thread owns, not this
mechanism's. Ambient is untouched, as the microcode
has it. Nothing here has a strength knob: how dark the hull goes is the two
maps' answer, not a constant of this project's.

Tier-wise it belongs to `original`, because it is HD's own mechanism and
consumes HD's own data; `blob` and `off` leave the hull as before, and
`mapped` does not use it either - that tier's depth map already shadows the
hull geometrically, and adding the baked mask on top would double-count the
bridge.
6. ~~**Measure 2048**~~ - **done 2026-09-02**, and it moved the design: 2048 has
   a shadow runtime of its own, a shadow light of its own, and six occluders
   that re-proved the payload closure on a second platform.
7. **`mapped` - landed 2026-09-04, two cascades since 2026-10-25.** A
   depth map every surface casts into and every lit surface reads, opt-in, this
   project's own: `shadow::map::Map::render_depth` fills it and `mesh.wgsl`
   compares against it. Offered on every title, because unlike `original` it
   asks the disc for nothing but geometry - and on HD it ships *alongside* the
   authored path rather than above it, with `original` still the one to prefer
   there.

   **In a split, each view redraws the map around its own craft** (2026-10-13), not
   around slot 0: the fit reads `RaceView::viewed_slot`, and a later view redraws only the
   depth map in its own encoder. A single-view race is unchanged. Cost: about 0.1 ms of
   CPU a view on a discrete card, and 1 to 1.6 ms of iGPU time a view because the whole
   circuit is drawn into every map - see [split-screen.md](split-screen.md#cost).

   **Since 2026-10-25 what moves casts, and the still circuit does not.** Every
   title already authors the scenery's shadows in its own lighting (Pulse's vertex
   colours, HD's and later titles' lightmaps), so casting the circuit too darkened
   them a second time from a sun of our choosing - and gave the map's box an edge.
   The report on Moa Therma White: under the stadium's roof the road
   was shadowed to about 110 units ahead and lit past that, along a straight line
   that travelled with the craft, because a receiver outside the one box
   `MAPPED_RADIUS` (70) across read lit. Reproduced at tick 1500 by diffing
   `--shadows mapped` against `off`.

   The casters now are the craft (a wreck once eliminated), the weapon bodies in
   flight - rockets, mines, bombs, shurikens; the plasma ball and cannon round are
   light and cast nothing, **chosen** - and the circuit's animated parts. Those
   are grouped per `Anim Transform` node at load (`drawable::moving`) and cast at
   the node's world matrix this frame, the one the vertex shader applies, which
   also closes the suspicion recorded below that a node cast from its time-zero
   place. A node casts into a layer only when its bound at this frame's matrix
   reaches the layer's box: Pulse's circuits author 2 to 69 nodes, and at most 7
   reach the near box and 21 the far one in the frames sampled.
   `the_mapped_depth_map_never_records_the_static_track` counts every range drawn
   from the circuit's own buffers and fails if a static one comes back.

   **Two layers**, because a shadow box still has an edge for small casters: the
   depth map is a two-layer array at one binding, layer 0 the near box (radius 70,
   40 ahead) and layer 1 a far box (`MAPPED_FAR_RADIUS` 400, `MAPPED_FAR_AHEAD`
   280 ahead) filled by `Map::render_depth_far`. `shadow.wesl` reads the near
   layer inside its box, blends into the far one across the near box's outer tenth
   (`CASCADE_RIM`) and fades the far one to lit across its own, so a craft ahead
   does not gain its shadow at a line. The far bias is the near one rescaled to
   the deeper box. `the_near_box_sits_inside_the_far_one` holds for every heading
   and light tilt tried and fails with the far radius cut to 100. The caster
   uniforms are one dynamic-offset bind group, `MAX_DEPTH_CASTERS` (512) a layer.

   **The craft under a roof.** With the circuit not casting, a craft under a deck
   would read full sun. On HD that is answered by the title's own law: under
   `mapped` the sun-occlusion maps render as under `original` - the road's baked
   lightmap darkness under the craft multiplies the hull's sun - with the
   self-shadow layer left empty, because the depth map already shadows the hull
   with itself. HD single race at tick 3000, hull mean grey: `off` 187.0,
   `original` 180.7, `mapped` 180.6. Pulse needs nothing: its own `original`
   leaves the hull at full sun under Moa Therma's roof too (194.71 under both
   `original` and `off`), so darkening it would be an invention.

   Checked on the reporting frame: the diff against `off` is the craft's own shadow
   and nothing else; HD's single race likewise.

   **2048 and Omega: checked, applies.** The occlusion path runs under `mapped` on
   the same condition as under `original` (no authored hulls, the rig's light on),
   so on both it does what `original` already did there: single race at ticks 900
   and 2400, hull-box mean grey `original` within 0.75 of `off` on both titles, and
   `mapped` 0.5 to 1.3 below `off` - the craft's own shadow on the road inside the
   box. Every title authors animated nodes, so moving scenery casts on all of them:
   the default circuit's count is HD 37, 2048 122 (`2048-PCSF00007.vpk`), Omega 81,
   with 2 to 9 reaching the far box at tick 900.

   **Cost**, `OAG_RENDER_BENCH=300 OAG_RENDER_GPU_BENCH=100`, `perf-probe` release,
   RX 7800 XT, load 1 to 5, against the merge base, medians of two runs (GPU / CPU,
   us): Moa Therma White's roof frame 721 / 142 to 715 / 138; Pulse single race at
   tick 2100, eight craft, 1197 / 267 to 1223 / 268; HD single race at tick 3000
   1517 / 394 to 1686 / 525, which is the sun-occlusion pass `original` already
   pays there. Not measured on the Deck or an iGPU, where drawing the whole circuit
   into the map was the cost - 1 to 1.6 ms a view
   ([split-screen.md](split-screen.md#cost)) - and is now gone.

   **Nothing in it is recovered.** The depth format, the 2048 resolution, the
   two cascades and their fits, the four-tap comparison, the slope-scaled bias,
   the darkness - all this project's. The one thing it takes from a title is
   the *direction*: the circuit's own sun where there is one, and the direction
   that title's own shadows are cast along where there is not
   (`oag_pulse::shadow::AUTHORED_AXIS`), so switching tiers changes what is
   shadowed rather than where the light is. That fallback is not cosmetic:
   `Light::stand_in`'s direction is straight *up*, and a vertical light puts
   every craft's shadow exactly beneath it where the craft hides it.

   **Two bugs found and fixed on the way, both of which shadowed *something* and
   so looked like they worked:**

   - ~~**The map lookup was mirrored vertically.**~~ **Retracted 2026-09-11 -
     this "fix" was the mirror.** The claim was that glam's `rh::proj::directx`
     projections output Y-down NDC; they are **Y-up** with a `0..1` depth,
     which glam's own `camera/rh/proj.rs` states, and a wgpu render target
     rasterises `ndc.y = +1` into texel row 0. So `uv.y = 0.5 - ndc.y * 0.5`
     was right and the `ndc.y * 0.5 + 0.5` that replaced it read every map
     mirrored about its horizontal axis. A caster near the middle of its own
     map still lands near the middle under a mirror, which is exactly why
     both tiers appeared to work with it: on HD the coverage tier put each
     craft's shadow on the wrong side of the craft with its silhouette
     turning the wrong way as the craft turned relative to the sun, and in
     the `mapped` tier - whose box is centred `MAPPED_AHEAD` in front of the
     player - the mirror threw the player's own shadow about twice that far
     away, which is the "gap" recorded below. Pinned by an off-centre caster in
     `shadow_map_coverage.rs`, read back through the receiver's own formula.
   - **The shadow term reached one fragment entry point of five.** `mesh.wgsl`
     has `fs_main`, `fs_main_blend`, `fs_main_alpha_test` and the two
     `_velocity` twins, and a **race draws through the `_velocity` pair** - so
     the first cut shadowed the scenery that a blended material happened to
     draw and left the entire road untouched. Four debugging passes were spent
     on the projection maths before the entry points were counted.

   ~~**The gap: a craft's own shadow does not appear on the road.**~~ **Closed,
   measured 2026-11-17.** The mirrored lookup above was the cause, and the
   animated nodes have cast at their own matrices since 2026-10-25, so the
   caster shader's missing node transform is no longer a suspect either. On
   Wipeout HD at Talon's Junction's grid, from the camera of the original's own
   capture (`data/reference/hd-capture/talons-grid-recheck/00`), the road beside
   the player's hull reads 21.5 % darker under `mapped` than under `off`, in the
   craft's outline; on Pulse (Talon's Junction, tick 600, chase camera) `mapped`
   against `off` changes 39,824 pixels, the road behind the craft among them.
   [`hd_craft_shadow_ground_truth.rs`](../../crates/game/tests/hd_craft_shadow_ground_truth.rs)
   pins the HD figure. What a player sees: the shadow is there, fainter than
   `original`'s (22 % against 27 to 30 %) and softer, see
   [Shadow resolution](#shadow-resolution).

Steps 1-6 have landed, step 5 on Pulse only. **What is next is a title, not a
step**: `original` on HD is its shadow-map pipeline and on 2048 its
proximity pair, and both are their own piece of work. Step 7, `mapped`, is
untouched and stays that way until someone wants it.

**Verified on HD against `off`**, one camera pose, 2026-09-04: 1,289 pixels
change at a worst delta of 58, and the difference carries the road's own
hexagon pattern - which is what a multiply into the surface colour looks like
and a flat decal does not.

**Verified on Pulse against both other tiers**, at one camera pose, 2026-09-04:
`off` against `original` changes 4,625 pixels at a worst delta of 134, `off`
against `blob` 5,259 at 70, and - the check that says the two tiers draw
*different things* rather than the same thing twice - `blob` against
`original` 5,720 at 126. The projected hull's own placement is asserted rather
than eyeballed: every vertex lands exactly one `LIFT` above the contact plane,
and the polygon's centre sits `0.836` units from the contact point under a
craft whose hull is `10.5` long
(`crates/raceplay/tests/shadow_ground_truth.rs`).

## Shadow resolution

2026-11-17, `shadow-tier`. The observation from play: ours are
also much less sharp. Measured, then fixed where it was a deviation, then
offered as a setting.

**The measurement.** One view, Wipeout HD, Talon's Junction's grid from the
camera of an RPCS3 capture of the original (`data/reference/hd-capture/talons-grid-recheck/00`,
1278x718; ours `--race --opponents --ticks 0 --team FEISAR` at its
`--camera-pose`, 1280x720, MSAA and reconstruction off). The player's shadow
lies on the road beside the hull. Its left edge is crossed by horizontal
scanlines (rows 598 to 626), and per scanline the width is `0.8 * contrast /
steepest one-pixel step`, which is a linear ramp's 10 to 90 % width; the
figure is the median over the rows. For ours the profile is coverage,
`1 - frame / off`, so the road's texture divides out; for the original there
is no `off` frame, so it is luminance and the road's lettering is in it
(quartiles 1.46 to 2.06 px).

| | edge width, px at 720p | coverage inside |
| --- | --- | --- |
| the original | **1.72** | - |
| `original`, before (512-texel side) | 2.29 | 0.27 |
| `original`, shadow resolution `original` (768) | **1.89** | 0.27 |
| `original`, `high` (1536) | 1.39 | 0.28 |
| `original`, `ultra` (3072) | 1.22 | 0.28 |
| `mapped`, `original` (2048 depth map) | 2.65 (7.7 by plateau crossings) | 0.22 |
| `mapped`, `high` and `ultra` (4096) | 2.25 (5.3) | 0.20 |

`mapped`'s edge is a four-tap comparison, a staircase of steep steps, so the
slope width flatters it; its width by 10 and 90 % crossings of the plateaus
is the bracketed figure. **Pulse's `original` is geometry and has no texel**:
the original's stencil volume and this renderer's polygon are both
pixel-sharp at any size (a matched pair, `pulse-psp/moa-therma-white`, shows
a hard edge in both), so nothing was changed there.

**The cause on HD: the box, not the filter.** The original fits each ship's
512-texel map to the ship's own bounding box, 12 to 21 units across (24 to 43
texels a world unit, [`shadow-model-maps.md`](../ghidra/functions/ps3-hdfury-eu/shadow-model-maps.md)).
This renderer's box is 24 units (`CRAFT_HALF_EXTENT`, the margin ours), so the
same 512 texels were 21 a unit and the edge a third wider. **The fix is the
density, and it is a chosen equivalent**: the nearest craft's side is 768
texels (32 a unit, the middle of the original's range), every other rank in
the original's ratio to it. Fitting the box to each hull's own bounds, which
is the original's law, stays open: a hull's vertex bounds reach far past the
hull on an HD `Ship.vex` (the trap recorded under "HD's hull is a receiver
too").

**The setting.** `graphics.shadow_resolution` in the title's render profile
(`oag_display::display::ShadowResolution`), a SHADOW RESOLUTION row under
SHADOWS on the ADVANCED graphics page, `--shadow-resolution` for one run.
Read when a race builds its scene, because every drawable binds the maps.

| value | craft maps (nearest side, atlas) | `mapped` depth map | what it is |
| --- | --- | --- | --- |
| `original` (default) | 768, 1536x1152 | 2048 | the original's texels per world unit on HD |
| `high` | 1536, 3072x2304 | 4096 | twice the texels a side: sharper than the original |
| `ultra` | 3072, 6144x4608 | 4096 | four times; the depth map is capped at 4096 (two `Depth32Float` layers are 128 MiB there) |

`oag_render::shadow::map::Resolution` carries the sizes; the atlas layout is
the same one scaled whole, and the receiver reads the atlas's size from the
texture. **What a player sees**: at `original` the nearest craft's shadow
shows the hull's notches where it showed a rounded patch, and at `ultra` the
edge is a pixel wide at 720p and stays clean at 4K. Blob shadows and Pulse's
hulls do not move with it.

**Cost on the Steam Deck (2026-11-18), unproven.** Whole-race HD bench
(`scripts/bench-render.py run hd --shadow-resolution <r>`, default circuit,
seed 1, autopilot, a release build from the Debian bookworm container with
`-C target-cpu=znver2`, commit `dd2ee83`), each setting against `original`:

| Size | `high` frame p50 / p95 | `ultra` frame p50 / p95 | `ultra` GPU p50 / p95 |
| --- | ---: | ---: | ---: |
| 1280x800 | -0.9 % / -0.2 % | -0.7 % / -0.1 % | -1.9 % / -0.5 % |
| 1920x1080 | -0.2 % / +0.4 % | +0.6 % / +1.3 % | +0.1 % / +0.0 % |
| 3840x2160 | +0.5 % / -0.0 % | +0.8 % / +0.2 % | -0.2 % / +0.2 % |

`original` p50 frame times: 5.63 ms, 7.79 ms, 20.75 ms. Every difference is
inside run-to-run noise. **Not proven to measure the setting**: a headless
HD frame at tick 400 of the same race was pixel-identical between `original`
and `ultra`, so the bench pose may draw no shadow edge the setting changes; a
result file does not record `shadow_resolution` either. Not investigated
further.

**Checked on the other titles.** Pulse's four tiers are pixel-identical before
and after at one pose (Talon's Junction, tick 600). `mapped` at the default
and `off` are pixel-identical on HD. **2048 and Omega: checked, applies, not
their own**: a forced `--shadows original` there goes through the same atlas
and so takes the new sizes, but neither title's own mechanism is built
("2048's and Omega's `original`" above), so there is nothing of theirs to compare an edge against.

## The shadow blinked, 2026-10-05: a flat polygon on a road that is not flat

The report from play: shadows flickering a bit, especially pronounced on Pulse
Zone races. The maintainer's Pulse (PSP) profile runs `original`, so the
shadow in question is the projected occluder hull
([`hull_triangles`](../../crates/render/src/shadow.rs)).

**What the cause was.** `hull_triangles` lays the whole hull on one plane, the
plane of the one collision triangle the craft's downward ray hit, a unit above
nothing but that plane (`LIFT`, 0.05). A hull is five units across and a road
curves; away from the hit triangle the plane stands under the road, and *which*
triangle is hit changes tick to tick as the craft crosses seams (the contact
normal steps by 0.02-0.04 per component when it does). So a part of the polygon
is buried under the road on one tick and clear of it on the next: a shadow
whose edge blinks. Faster craft cross more seams per second, which is why a
Zone race, where the speed climbs, shows it more.

**Measured, in this order** (all on the default Pulse circuit, `--autopilot`,
the maintainer's profile of 4x MSAA and high motion blur):

1. *Not the render settings.* The on-minus-off shadow mask swings 7-8 % tick to
   tick in all four of {motion blur off, high} x {MSAA off, 4x}, identically
   (`mean|d|` 1081, 1073, 1072, 1081 thousand). Upscaler and TAA were off in
   this profile (`reconstruction = "off"`), so they are not in the path.
2. *Not a placement jump.* Per tick the hull's area, centroid, strength and
   height are smooth (area 27.3-27.7 over 40 ticks; the centroid moves 0.03
   units at a seam).
3. *The polygon is buried.* `RaceSim::floor_above` casts from each polygon point
   along the normal into the circuit's own floor. In Zone, late in a lap
   (ticks 6000-6060), an unconformed polygon sat up to **0.70 units** under the
   road at `LIFT` 0.05, on **22 of 60 ticks**; at 3000 ticks 0.28 on 9 of 60;
   at 900 ticks 0.12 on 2 of 60. The same circuit as an ordinary race, at
   `LIFT` 0.15: 0.10 on 1 of 60 at 3000 ticks and nothing at 6000.
   [`shadow_stability_ground_truth.rs`](../../crates/raceplay/tests/shadow_stability_ground_truth.rs)
   prints all of it.
4. *The picture agrees, and says more.* Changed pixels, shadow on minus off,
   per tick over 20 ticks (Zone, tick 6000-6020): before, 3102 at worst against
   a steady 10-11 thousand, with a tick-to-tick alternation of 13.8 %. The
   collision floor is not what the player sees, though: conforming the polygon
   to the collision floor alone still dipped to 5026 (8.8 %), because the
   visible road stands a little proud of it. Raising `LIFT` is what closed
   that: 0.15 gives a worst tick of 10610 and 3.7 % (the road's own texture
   sliding under a shadow accounts for that residual); 0.3 and 0.6 look the
   same. Conforming matters too: `LIFT` 0.15 *without* it still dipped to 9398
   (7.2 %).

**The fix, two parts, both in the render side** (no simulation change):

- `oag_mesh::craft_shadow::HullShape::lay_on` splits each hull triangle once at its
  edge midpoints and moves every vertex to `LIFT` above the circuit's floor
  under it (`RaceSim::floor_above`: a unit above, two below, nearest hoverable
  hit). A flat triangle over a concave road is buried between its own vertices
  however well they are placed - fitting vertices alone left 0.12 at a
  triangle's centre, one split brought it to 0.056.
- `LIFT` from 0.05 to 0.15. **Chosen, not measured**: the smallest of the
  values tried (0.05, 0.15, 0.3, 0.6) that removed the dips.

The test is disc-backed (`the_shadow_polygon_is_not_buried_under_the_road`): the
conformed polygon stays within 0.1 of the floor over three 60-tick Zone
windows, and the unconformed one must still exceed 0.3, so the probe cannot
lose its sensitivity unnoticed. The blob tier shares `LIFT`.

**What was not done.** The original was not captured: nothing here says
whether PPSSPP's software renderer shows the same blink, and Pulse's stencil
volume is depth-tested against the visible road, so it plausibly cannot bury
at all. The plume covers most of the shadow at the default chase camera, so
the blink reads as a flicker at the craft's tail rather than a shape; the
frames are in the lane's scratch report. `RaceSim::floor_above` runs about 240
casts per craft per frame at `original`, and is **the whole cost of the hull
gather**: on Pulse's eight-craft Single Race grid (release build, 300 ticks)
the placement rays took 10 us a tick, `hull_triangles` 20 us and
the laying on the road (`HullShape::lay_on`) 1,722 us. The gather is taken once per tick and lerped between
ticks now - see [split-screen.md](split-screen.md#cost), "The shadow gather per
tick" - and `HullShape::lay_on` asks the road once per distinct point rather than once
per output vertex (a triangle's twelve places are six points, and the ear-clipped fan
shares more): the same vertices bit for bit, 1,196 us a tick before and 417 after on
the same grid ("The floor rays ask the road once per point").

## Constraints this touches

- **The occluder parser lands in `oag-formats`, which
  [`just check-determinism`](../architecture/determinism.md) scans.** `f32`
  only, no `mul_add`, no reassociation. The drawing side in `oag-render` is
  exempt and may use anything.
- **No gameplay crate learns about shadows.** A shadow is drawn from the state
  snapshot the simulation already emits; nothing in `oag-gameplay` gains a
  field for it.
- **`shadows.rs` is a new file under the 1,000-line rule** and its
  `#[cfg(test)]` block belongs in `display/tests.rs`, since `TEST_BASELINE` is
  empty and rule 2 has no exemptions.
