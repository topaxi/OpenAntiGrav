# `cloudCube`/`cloudGroup`: both are registered, and `cloudGroup` is what draws

| | |
| --- | --- |
| **Binary** | `PSP_GAME/SYSDIR/BOOT.BIN` (Pulse, PSP, UCUS-98712) |
| **Subsystem** | scene-graph environment nodes |
| **Related** | [`vex.md`](../../../formats/vex.md) (the class-ID table, the 46 registration sites), [`skycube.md`](../../../formats/skycube.md) (the open question this page closes), `crates/vex/src/cloud.rs` (the parser this page's evidence backs) |

`docs/formats/skycube.md`'s Open section speculated `cloudCube` `0x3d8` might
have no registration site at all, by analogy with `engine_fire`/`exitglow`/
`gate` - none of which do, yet all three are authored. **That guess is
refuted for both cloud classes.** Both `cloudCube` `0x3d8` and `cloudGroup`
`0x3d9` are registered, each with its own method table, and `CloudGroup_Init`
is a real, substantial function - not the "return `&self`" compiler stub a
first read of its `+4` slot suggests.

## Summary

| Claim | Confidence |
| --- | --- |
| Both classes are registered via `Vex_RegisterClass` | **92** |
| `cloudGroup`'s method table overrides `draw`; `cloudCube`'s does not | **90** |
| `CloudGroup_Init` reads its colour ramp, sprite size, overlap and seed from the node's own named-attribute list, by name | **90** |
| The shared cloud texture is `Data\Tex\Cloud\Wipeout_Clouds_D_128x64x4.mip` | **92** |
| `cloudGroup`'s draw is a rotating, camera-facing billboard per instance, its corners turned by `g_camera_roll - phase` in view space | **92** - read to the instruction and matched live on 28 sprites; see below |
| Each sprite's rotation rate is a per-instance random draw, not a shared constant | **88** - `Psys_RandFloatRange` call read directly |
| The GE state for the draw (blend, depth, fog, lighting, cull) | **90** - read off `CloudGroup_ApplyDrawState`'s literal `Gu_*` calls |
| Each sprite gets one flat baked colour from a ramp over the field's height, sampled at its bottom and top edge and averaged | **93** - read, and every baked colour word reproduced on four boots |
| A cube is a box: `volume * 0.1` records scattered `+/- 5` units along its own axes, half-size `(R +/- R*var) * 10 * scale` | **93** - read to the instruction, every record reproduced from the seed on four boots; see [the field](#the-field-cloudgroup_buildfield-0x08933c1c-and-the-cubes-records) |
| A group builds from every cube in its subtree, so a nested group's cube draws two fields | **88** - the walk is read and two live groups shared one cube |
| Each sprite draws one cell of a 4x2 atlas over the texture; shipped cubes use cells 6 and 7 | **90** - tables read, UVs read live |

## `CloudCube_RegisterClass` (`0x08932138`) and `CloudGroup_RegisterClass` (`0x0893471c`)

Found the same way every other class's site is: among the 46 callers of
`Vex_RegisterClass` (`0x08908eb8`), one call each, matching the documented
template exactly - register the id, assign the base (`Transform`) method
table, then overwrite it with the class's own derived table:

```
08932138: addiu sp,sp,-0x10
0893213c: lui   a0,0x8b6
08932140: sw    s0,0(sp)
08932144: addiu s0,a0,0x5dc8          ; s0 = &DAT_08b65dc8, the descriptor
08932148: move  a0,s0
08932154: jal   Vex_RegisterClass
08932158:  li   a1,0x3d8               ; class id, in the call's delay slot
0893215c: lui   a0,0x8ad
08932160: addiu a0,a0,0x22f4           ; DAT_08ad22f4, the Transform base table
08932164: sw    a0,0x38(s0)            ; assigned first ...
08932170: jal   FUN_08a6ba64
...
08932184: sw    a0,0x38(s0)            ; ... then overwritten with the derived one
08932188: jal   FUN_08a72d10
```

`FUN_0893471c` is byte-for-byte the same shape for class `0x3d9`. Both are
direct `Vex_RegisterClass(descriptor, class_id)` calls with no indirection, so
this is as solid as any of the 46 registrations `vex.md` already documents -
confidence **92**, capped by the rubric rather than by any doubt in the
reading.

Renamed `CloudCube_RegisterClass` and `CloudGroup_RegisterClass`
respectively; both above 70.

## The method tables: `0x08ad299c` (`cloudCube`) and `0x08ad2a24` (`cloudGroup`)

`0x88` bytes apart, matching the stride every other pair of adjacently-linked
classes shows (`exhaust.md`'s `Engine Flare`/`Trail`). Read directly with
`read_memory`, 17 pointer slots each at `+0x0c, +0x14, .., +0x84`:

| Offset | Role (by `exhaust.md`'s convention) | `cloudCube` | `cloudGroup` |
| --- | --- | --- | --- |
| `+0x24` | update | `FUN_0892b7cc` (own) | `FUN_089326c0` (own) |
| `+0x34` | submit | `FUN_0892b638` (own) | `FUN_089326d4` (own) |
| `+0x44` | draw | `FUN_0894485c` (**base default**) | `FUN_0893280c` (own) |
| `+0x54` | (unnamed) | `FUN_08931918` (own) | `FUN_0893240c` (own) |
| `+0x6c` | (unnamed) | `FUN_089319a8` (own) | `FUN_089324e4` (own) |
| `+0x74` | (unnamed) | `FUN_08931a24` (own) | `FUN_089325bc` (own) |
| `+0x7c` | init | `FUN_08931b28` (own) | `FUN_08933048` (own) |
| `+0x84` | (unnamed) | `FUN_08931920` (own) | `FUN_08932414` (own) |

Every other slot on both tables (`+0x0c, +0x14, +0x1c, +0x2c, +0x3c, +0x4c,
+0x5c, +0x64`) holds one of the `0x08944xxx`-range addresses `exhaust.md`
identifies as the shared `Transform` base defaults - unoverridden on both
classes.

**The one asymmetry that matters for rendering: `cloudCube`'s `draw` slot is
the inherited base default, and `cloudGroup`'s is its own function.** A
per-node draw dispatch on a `cloudCube` instance calls the same no-op every
undrawn class does; `cloudGroup` is what actually issues geometry. This is
read directly off two `read_memory` calls, not inferred - confidence **90**.

Both classes override *more* slots than the four `exhaust.md` names
(`+0x54`, `+0x6c`, `+0x74`, `+0x84` beyond update/submit/draw/init) - left as
`FUN_` per this project's confidence floor, since none has been decompiled.

## The `+4` field is a class-identity tag, not a dead handler

`FUN_08a72d04` (stored at `cloudCube`'s descriptor `+4`) and `FUN_08a72d10`
(`cloudGroup`'s) both disassemble to:

```
lui v0, <hi>
jr  ra
addiu v0, v0, <lo>       ; v0 = own address
```

A pure "return `&self`" stub - the exact mechanism `weatherpos.md` already
documented for `WeatherPos_RegisterClass`'s `+4` field: not a handler, an
opaque per-class identity token the registration call captures by invoking
the stub once at boot. Confirmed by disassembly rather than assumed from the
decompiler's summary, because the decompiler's rendering of this exact shape
(`return FUN_08a72d04;`) is easy to misread as "does nothing" - confidence
**88**.

## `CloudGroup_Init` (`0x08933048`)

| | |
| --- | --- |
| **Address** | `0x08933048` |
| **Confidence** | **90** |

Reached the same way `weatherpos.md`'s real constructor was: the stored
`+0x7c` init slot, resolved dynamically per node rather than through any
static call site.

Reads twelve named attributes off the node's own header, via the same
`header+0x06`/`+0x0e` list `oag_vex::vex::node_attributes` already decodes for
`AnimTransform_Bind`'s `LoopEnd`/`AnimEnd`/`FixedFrames` - confirmed here by
a second, independent consumer reading the identical list shape for entirely
different names, all of which appear verbatim at `0x08a88aa4` in the binary:

```
Overlap, Seed, SpriteRadius, SpriteRadiusVar,
HiColourR, HiColourG, HiColourB, HiAlpha,
MidColourR, MidColourG, MidColourB,
LoColourR, LoColourG, LoColourB, LoAlpha,
Midpoint
```

**One divergence from `node_attributes`'s own doc comment**: that comment
records the lookup as case-*sensitive* in the original
(`AnimTransform_Bind`'s `strcmp`). `CloudGroup_Init` looks its names up with
`strcasecmp` - case-*insensitive*. Both are read directly off their own
disassembly; the mechanism is shared, the comparison function is not. Makes
no difference to any shipped file, because every cloud attribute name on
`05_Track` matches case-exactly, but recorded on
[`node_attributes`'s own doc comment](../../../../crates/vex/src/vex/attributes.rs)
so the next consumer of that list does not assume one comparison rule covers
every caller.

An attribute absent from the list reads as `0.0`, including `Seed` - except
that when `Seed` resolves to exactly `0`, the constructor takes it as "unset"
and re-rolls one: `Psys_RandIntRange(1, 9999)`. Every shipped `cloudGroup`
node's `Seed` is unset, so every shipped cloud gets a runtime-random seed
this project's parser does not reproduce. The draw itself is now read
([prng.md](prng.md)): the constructor first reseeds the particle generator
from clock-seeded libc `rand()`, so the re-rolled seed is genuinely
unpredictable - but everything downstream of it is not, because the group's
build (`FUN_08933c1c`) reseeds the same generator from `Seed` right before
the per-sprite draws.

The shared cloud texture load is guarded by `DAT_08ac01b4 == 1` - the first
`cloudGroup` ever constructed, process-wide - and stored in a static
(`DAT_08ac01b8`) every later instance reuses:

```c
FUN_089277ac(iVar7, s_Data_Tex_Cloud_Wipeout_Clouds_D__08a88b64, 0);
```

The string at `0x08a88b64` is `Data\Tex\Cloud\Wipeout_Clouds_D_128x64x4.mip`
- read directly, and confirmed present in `Data.wad` by
`crates/vex/tests/cloud_ground_truth.rs::the_shared_cloud_texture_is_in_data_wad`
(entry size 11,920 bytes, identical to `grabbedEngineFlare128x64x8.mip`'s -
both a 128x64 image with the same mip-chain shape `oag_texture::texture`
already decodes, per that module's own doc comment). Confidence **92**.

The constructed instance is appended to a global list
(`&DAT_08b30f10`, capacity `0x20` = 32, count `DAT_08ac1eec`) that
`CloudGroup_Draw` below iterates - so multiple `cloudGroup` instances draw
through one shared pass rather than each drawing itself independently.

## The field: `CloudGroup_BuildField` (`0x08933c1c`) and the cube's records

**Confidence 93** for every step below (read to the instruction 2026-10-04,
`pulse-clouds`, and reproduced exactly from live RAM on four boots; see
[Live check](#live-check-four-boots-every-record)). Not 95: one binary.

A `cloudCube` is not a sprite. It is a box the group scatters sprite records
through, and a `cloudGroup` builds one field from every cube it collects.

### Collection: `Vex_CollectNodesOfClass` (`0x08a72d1c`), 88

`CloudGroup_Init` calls `FUN_08a72d1c(group, group+0x78, 0x20, &count, probe)`
with `probe`'s class tag set to `cloudCube`'s (`FUN_08a72d04`). The function
appends the node when its `+4` tag matches and there is room, then recurses
into its first child (`+0x10`) and each sibling (`+0xc`). It is a preorder
walk of the group's **whole subtree**, up to 32 cubes, and the count lands in
`group+0x74`. A group that collects no cube is queued for destruction.

**A nested group's cubes are collected by every group above them.** On
`05_Track` the outer group (`0x09790220` in one boot) and the group inside it
(`0x097903e0`) both held the same single cube, and each built its own 46
records from its own seed and coloured them from its own ramp. That cube
draws two fields. The cube's own `+0x74` points to its nearest group (the
inner one), and that pointer is where the half-size's `SpriteRadius` and
`SpriteRadiusVar` come from.

The name's confidence is 88 rather than 93: the walk is read and the two
groups were seen sharing the cube, but nothing else calls it with a different
class.

### `CloudCube_Init` (`0x08931b28`) and `CloudCube_CountRecords` (`0x08931bec`)

`CloudCube_Init` measures the length of each of the first three rows of the
parent's matrix (`FUN_089451dc(parent)`, `vdot_t` then `vsqrt_s`) into
`+0x7c/+0x80/+0x84`, and stores their product, the cube's volume, at `+0x78`.
`CloudCube_CountRecords` stores `(int)(volume * 0.1)` (`DAT_08a88a90` reads
`0x3dcccccd`) at `+0x88`. Live: `05_Track`'s first cube has row lengths
`7.76697` on all three axes, volume `468.55`, and authors 46 records.

### `CloudCube_ScatterRecords` (`0x08931c3c`)

Read off the disassembly, with `f12 = 10.0` from `DAT_08a88a94` (`0x41200000`)
and `f24 = 0.5`. For each of the cube's records:

```text
u = Psys_RandFloatRange(-sx, sx) / sx * 10 * 0.5     ; one draw per axis, x then y then z
position = row0 * ux + row1 * uy + row2 * uz + row3  ; the cube's world matrix (+0x30)
half     = (R + Psys_RandFloatRange(-R*var, R*var)) * (payload.scale * 10)
record.+0x14 = the cube's index in the group           ; -1 once culled
```

`R` and `var` are `SpriteRadius` and `SpriteRadiusVar` of the cube's `+0x74`
group. So a record lands anywhere in a box `+/- 5` units along each of the
cube's own axes before its scale: the editor's cube is 10 units on a side.
On `05_Track`, `R = 4`, `var = 0.2` and `scale = 1` give half-sizes in
`[32, 48]`. That is the "about 9.4" factor this page's earlier Open item
measured: it is 10 times the authored radius, give or take the variance.

The routine also stores a `(2, 2, 2)` vector (`5 * 0.4`) on the stack and
never reads it.

### `CloudGroup_BuildField` (`0x08933c1c`), in order

1. Sum the cubes' record counts into `+0x184` and allocate the records.
2. `PsysRng_Reseed(group.Seed)`.
3. `CloudCube_ScatterRecords` per cube, in collection order.
4. `CloudGroup_CullOverlappingSprites` (below).
5. Measure the field's bounds into `+0x100` (min) and `+0x110` (max): each
   record's position `+/- half`. **The live-record test here reads record 0's
   flag on every pass** (`0x08933d74`: `lw a0,0x14(a0)` off the array base,
   with no index). Record 0 is never culled, so culled records widen the
   bounds too. The live bounds matched that and not the survivors'. Their
   centre goes to `+0x120`.
6. `CloudGroup_BuildDisplayList` (below), which continues the same stream.

### The atlas: `CloudGroup_BuildAtlasUvs` (`0x089322f8`), 90

Called once from `CloudGroup_Init`, it fills `0x08af28a8` with eight cells of
four packed UVs each: cell `i` covers `u` from `(i % 4) * 0.25` to `+0.25`, and
`v` from `(i / 4) * 0.5` to `+0.5`. That is a 4x2 grid over the 128x64 cloud
texture. The corners are listed as `(u0, v1), (u0, v0), (u1, v1), (u1, v0)`.
Each UV is packed by `FUN_0893226c` as `u * 32767` in the low half and
`v * 32767` in the high half (GE 16-bit texture coordinates).

`CloudGroup_BuildDisplayList` picks a cell per sprite by the cube's payload
`kind` (`**(cube+0x64)`), from four small tables read with `read_memory`:

| `kind` | Draws, in order | Cells |
| --- | --- | --- |
| 0 | `Psys_RandIntRange(0, 3)`, phase `(0, 2*PI)`, rate `(-0.002, 0.002)` | `0x08ac01bc` = 0, 1, 2, 3 |
| 1 | `Psys_RandIntRange(0, 1)`, phase `(0, 2*PI)`, rate 0 | `0x08ac01cc` = 4, 5 |
| 2 | `Psys_RandIntRange(0, 1)`, phase `(0, 2*PI)`, rate `(-0.002, 0.002)` | `0x08ac01d4` = 6, 7 |
| 3 | `Psys_RandIntRange(0, 0)`, phase `(-PI/16, PI/16)`, rate 0 | `0x08ac01dc` = 0 |
| other | no draw | whatever the record holds |

Every shipped cube is `kind == 2`, so every shipped cloud draws the right half
of the texture's bottom row. The live vertex buffer confirms both: variant 6
sprites carry `u` 0.5 to 0.75 and `v` 0.5 to 1.0, and variant 7 sprites
carry `u` 0.75 to 1.0. Among the positions read live at `bank1`
(`roll2.json`), the cell's bottom-left texel `(u0, v1)` sits on the corner at
`(-h, -h)` before the rotation, `(u0, v0)` on `(-h, h)`, `(u1, v1)` on
`(h, -h)` and `(u1, v0)` on `(h, h)`.

### Live check: four boots, every record

a throwaway script, not kept ports `PsysRng` and the steps above
in numpy `float32`, takes each group's seed and its cubes' matrices out of a
RAM dump, and compares against what the original built:

| Dump | Layout | Seeds | Authored | Kept | Result |
| --- | --- | --- | --- | --- | --- |
| `pulse-bloom-roll/ram0.bin` | `05_Track` forward | 2079, 6378, 9169 | 46, 46, 277 | 14, 14, 74 | all equal |
| `ram1.bin` | forward | 1513, 9888, 8684 | 46, 46, 277 | 12, 13, 78 | all equal |
| `ram2.bin` | reversed | 6730, 1161, 4862 | 46, 46, 277 | 10, 14, 84 | all equal |
| `ram3.bin` | forward | 9259, 3322, 5961 | 46, 46, 277 | 13, 13, 75 | all equal |

"All equal" means: every authored position and half-size to within
`1.2e-4` units, the culled set exactly, and every kept sprite's cell, rate and
initial phase. Every baked colour word is equal too, so the ramp below is
evaluated exactly. The phases had not advanced in these dumps. Each dump was
taken with the camera away from the clouds, so the draw that advances them
had not run (see [`CloudGroup_Draw`](#cloudgroup_draw-0x0893280c)).

**The four cubes near x = -1000 to -1120 are the third group**, and the
original builds and keeps them (`0x097a9b50` in the first boot: 277 authored,
74 kept). The earlier lane's scan missed it because its filter required at
most 64 authored records.

The Rust port (`oag_fx::cloud::field`) builds from our own parse of the
track rather than the RAM's matrices.
`crates/fx/tests/cloud_field_ground_truth.rs` pins it against the first
boot's values: counts, first and last records, cull, cells, rates and colours.

## `CloudGroup_Draw` (`0x0893280c`)

**Confidence 92** (read to the instruction 2026-10-04, `pulse-bloom-roll`, and
checked live the same day; below). Earlier passes left this `FUN_0893280c` at
65 because the corner arithmetic had not been decoded. It is now.

```text
0x08932830  f20 = g_camera_roll (0x08ab10a8), read once per call
0x08932844  push: copy the current view matrix (param_2 + *(param_2+0x1694)*0x40 + 0x1410)
0x089328cc  load 0x08a907a0 (the identity, read: 1,0,0,0 / 0,1,0,0 / 0,0,1,0 / 0,0,0,1)
0x08932900  Gu_SetMatrix(1, identity)   ; view
0x0893290c  Gu_SetMatrix(2, identity)   ; model
0x08932914  s2 = *(inst+0x194)          ; the vertex buffer the display list draws
0x0893291c  Gfx_BindTexture(DAT_08ac01b8)
for each of *(inst+0x188) records r (stride 0x20, at *(inst+0x190)):
  0x08932964  r.phase += r.rate          ; stored back, no dt
  0x0893296c  a = r.phase - g_camera_roll
  0x08932998  s, c = sin a, cos a        ; vmul by vcst 2/PI, then vsin/vcos
  0x089329b4  centre = view * r.position ; vtfm4.q with the saved view matrix
  0x089329c8  corners, h = r.half_size:
              (-h,-h) -> (-(s+c), s-c) * h      (h,-h) -> (c-s, -(s+c)) * h
              (-h, h) -> (s-c, s+c) * h         (h, h) -> (s+c, c-s) * h
  0x08932a34  six vertices, 0x20 apart (first and last repeated), 0xc0 a sprite
0x08932a70  Gu_CallList(*(inst+0x1a8)); pop the view matrix, Gu_SetMatrix(1, ...)
```

Each corner `(x, y)` lands at `(x cos t - y sin t, x sin t + y cos t)` with
`t = g_camera_roll - phase`: the corners are rotated by **`roll - phase`** from
the view's right towards its up, and they are added to the centre **after** the
view transform. The quad is built in view space and drawn with identity view
and model matrices. The view matrix moves the centre only, which is why the
quad always faces the camera.

`g_camera_roll` is `Camera_SubmitScene`'s roll ([weather.md](weather.md), 88):
the angle a level line in the world makes on the screen. Adding it puts the
spin's zero on the world's horizon rather than on the screen's, so a cloud
holds its orientation in the world while the camera banks, and spins only by
its own `rate`. Earlier versions of this page called the global the camera's
heading (yaw). By the mist lane's reading, and by the check below, it is the roll.

**Live, de Konstruct Black (`05_Track` forward), PPSSPP software renderer,
2026-10-04**. The two
`cloudGroup` instances were found in RAM by their `+0x184/+0x188/+0x190/+0x194`
shape (`0x09790220`, `0x097903e0`; 46 authored records, 14 drawn, each). At
19 pauses near the clouds (section 34), steering both ways, the angle read off
every drawn quad's vertices (`atan2` of its first edge) equals
`phase - g_camera_roll` for all 28 sprites:

- at a steady roll (`0.61`, `0.82`, `-1.03` rad) to `0.0000`-`0.0003` rad;
- while the roll swings, to at most `0.046` rad, about one frame's change
  in the roll. The pause can land between `Camera_SubmitScene` writing the
  next roll and this draw reading it.

The half-size read off the vertices equals the record's `+0x10` to two decimals.
Not 95: one binary.

**Where the camera is far from the clouds, the draw does not run.** At the
start line (section 16) and section 29, the phases did not move across 20
pauses and the vertex buffer held uninitialised words. Why is
[What gates a group](#what-gates-a-group-2026-10-12), below: a section's PVS
row, not a distance.

## What gates a group (2026-10-12)

**Confidence 85** for the gate as a whole; 90 for who calls what; the frustum
half is `section-view-cull.md`'s, not re-measured here. `pulse-clouds`,
headless Ghidra plus PPSSPP v1.20.4 (software renderer) on `pulse-psp-usa.chd`,
de Konstruct Black (`05_Track` forward).

The `draw` slot (`0x08ad2a68`, holding `CloudGroup_Draw`) has no direct caller.
`Gfx_FlushRenderManager` (`0x0891e3c0`) runs it for every entry the frame
queued: its loop calls `(*(node+0x38))->draw` on each `Gfx_Enqueue`d node, with
no test of its own. A group is queued only by its `submit` slot,
`FUN_089326d4`, which always enqueues and returns 1 (the depth only picks the
sort key). So neither slot is the gate; what decides is whether the node walk
**calls `submit` at all**.

```text
SceneNode_SubmitTree (0x08944160), the generic node-tree walk:
  if node.flags(+0x2c) & 8: return 0
  ok = (*(node+0x38) + 0x30)->submit(node)          ; vtable slot +0x34, jalr at 0x089441a8
  if ok == 0: return                                ; children are NOT visited
  for child in node.+0x20, then each child.+0x24:   ; recurse when child.flags & 4
      SceneNode_SubmitTree(child)
  ... then the node's +0x38 slot (post-submit)
```

A `cloudGroup` hangs off a `Section_NN` branch node, and that branch's submit
is `Node_TestSectionVisible` (`0x0892b638`,
[section-view-cull.md](section-view-cull.md)): it returns 0, so the walk never
reaches the group, when `(1 << id) & row == 0`, where `id` is the byte at
`*(*(branch+0x54) + 0x58)` (the `section` node's index) and `row` is
`Gfx_GetVisibleSectionMask` (`0x0891e908`): the 64-bit word at
`g_display + 0x5bb8 + 8 * view_section`, `view_section` being `0x08ab10a0`.
A group that is not submitted is not queued, so it is not drawn, and
`phase += rate` lives in the draw, so it does not advance either: **one test
gates both**.

Measured:

- **Caller, live.** With the craft in section 35, a breakpoint on
  `FUN_089326d4` hit with `ra = 0x089441b0` (the instruction after the walk's
  `jalr`), `a0 = 0x097a1850` (the outer group). Breaking on `0x08944160` with
  `a0 == node` and following `s0` up (eight levels, every `ra = 0x08944200`
  until the root, `ra = 0x08804b3c`) gave the chain group, branch `0x08fe01b0`
  (class `0x08ad22f4`, submit `0x0892b638`), then seven more ancestors.
- **The gate, live.** The branch's section object (`0x08fe0260`) gives id 39
  (`Section_24` in its box's name field). The outer group and the group nested
  in it both sit under it; the third group sits under id 50 (`Section_35`).
  Row of section 35 is `020803ff00000062`: bit 39 set, bit 50 clear. Row of
  section 16 (the start line) is `00800600000f0000` and of section 29
  `02090033f000801a`: bit 39 clear in both. With the craft placed back at
  section 35 the breakpoint on the group's submit hit; at the start line it
  never did in 8 s. That matches the 20 still pauses recorded above.
- **The rows are the file's own.** All 61 rows read from `g_display + 0x5bb8`
  equal `oag_vex::pvs::TrackPvs::visible_from` for `05_Track`, except ids 46
  and 56, which no `section` node declares: the original's row holds only its
  own bit (`FUN_08922974` ORs `1 << id` into the section data's mask), ours
  answers all-visible by the project's undeclared-id rule.
- **`FUN_08922974`** (`Section_BindVisibilityRow`, 78, no direct caller: a
  method of the section class) is the writer of those rows.

`oag_fx::cloud::Layer` now holds each group's governing section
(`oag_vex::pvs::governing_sections` of the group's node) and takes the frame's
section mask: a group whose bit is clear is neither advanced nor drawn. The
raceplay seam passes `VisibleSet::mask()`, which already folds the box-in-view
tier in (`section-view-cull.md`), and all-visible where the view's section is
unknown or culling is off. **Differences kept, not resolved:** our set is the
craft and camera rows with adjacency padding, the original's is the one row of
`view_section` (`Camera_UpdateSpectatorView` publishes the craft's section
there); and the original advances per rendered frame, ours per simulation tick.
Tests: `crates/fx/src/cloud/tests.rs` (a gated group neither draws nor
advances; an ungated one always does) and
`crates/fx/tests/cloud_field_ground_truth.rs`
(`the_forward_layout_gates_its_groups_by_section`: sections 39, 39 and 50).

Names: `SceneNode_SubmitTree` (`0x08944160`, 85),
`Gfx_GetVisibleSectionMask` (`0x0891e908`, 80), `Section_BindVisibilityRow`
(`0x08922974`, 78). `Node_TestSectionVisible` keeps its 80: this page's
measurement exercises its mask half live (the half that page scored 70), and
the score there is that page's to move.

Cross-title check: **not checked.** This lane read Pulse PSP's walk only. Pure and PS2 parity
stays open below; no 2048 or Omega cloud node was looked for, and neither
title's walk was read.

## `CloudGroup_ApplyDrawState` (`0x08932ab4`) and `CloudGroup_RestoreDrawState` (`0x08932b78`)

**Confidence 90.** `CloudGroup_Draw` never issues a `Gu_*` call itself for
state - it replays a pre-baked display list (`Gu_CallList(*(param_1+0x1a8))`,
built once by `CloudGroup_BuildDisplayList` below). The state that display
list's own recording opens with is `CloudGroup_ApplyDrawState`, read directly
off its body (`0x08932ab4`):

```c
Fog_Disable(g_display);
Gu_DepthMask(1);              // depth write off - exhaust.md's own convention
FUN_0891e988(g_display, 0xfdb2, 0x3e9, 0);  // Gu_TexFunc-shaped call, not identified further
Gu_DepthFunc(6);               // GU_GREATER - depth *test* stays on
Gu_TexScale(1.0, 1.0);
Gu_TexOffset(0, 0);
Gu_Disable(GU_LIGHTING);       // 10
Gu_Disable(GU_CULL_FACE);      // 5 - a camera-facing quad has no stable winding
Gu_Enable(GU_TEXTURE_2D);      // 9
Gu_Disable(GU_ALPHA_TEST);     // 0
Gu_Enable(GU_BLEND);           // 4
Gu_BlendFunc(GU_ADD, GU_SRC_ALPHA, GU_ONE_MINUS_SRC_ALPHA, 0, 0);
Gu_PixelMask(0xff000000);      // alpha channel not written
Gu_Color(0xffffffff);
Gu_TexWrap(GU_CLAMP, GU_CLAMP);
```

**This is a standard alpha blend, not the exhaust's additive one** - `GU_ADD,
GU_SRC_ALPHA, GU_ONE_MINUS_SRC_ALPHA` is a lerp toward the destination, the
opposite of `exhaust.md`'s `BLEND` (`SrcAlpha`/`One`). Depth test stays on
(`GU_GREATER`, this project's already-established equivalent of
`wgpu::CompareFunction::Less` - see `exhaust.rs`'s `HALF_SIZE_TO_WORLD` doc for
the same mapping used on the flare) but depth *write* is off, and the alpha
channel is masked out of every write (`Gu_PixelMask(0xff000000)`) - the same
"writes colour only" reasoning `exhaust::Pipeline` already documents for the
flare, here read directly rather than inferred from a reset. Lighting and cull
are both off, matching a billboard with no stable winding and no per-vertex
normal.

`CloudGroup_RestoreDrawState` (`0x08932b78`) is the bracket's other half,
called after the draw: `Gu_Enable(GU_LIGHTING)` then `FUN_0891e9d0`, which
re-enables fog only if the camera is presently inside a fog volume
(`Fog_FindVolume`). So the disable above is scoped to the cloud draw alone,
not a global state change - confidence **88**.

`FUN_0891e988`'s two integer arguments (`0xfdb2`, `0x3e9`) were not resolved to
a named `Gu_*` call in this pass; it forwards to `FUN_088111cc` unchanged, and
is left as a `FUN_`-named read rather than a guess.

## The rotation rate is a random per-instance draw, not a shared constant

**Confidence 88.** `CloudGroup_BuildDisplayList` (`0x08933ec4`) is what
allocates and bakes the per-sprite record array `CloudGroup_Draw` later reads
(`*(param_1+400)`, stride `0x20`/32 bytes) - the same field `+0x1a8` it writes
is the display list `CloudGroup_Draw` calls. Per record:

| Offset | Field | Source |
| --- | --- | --- |
| `+0x00` | world position (`x,y,z,w`) | copied from the authored/culled record |
| `+0x10` | half-size | copied from the authored record (`SpriteRadius` +/- variance) |
| `+0x14` | phase | `Psys_RandFloatRange(0, 2*PI)` - `0x40c90fdb` read back as **6.283185** |
| `+0x18` | phase rate | `Psys_RandFloatRange(-0.002, 0.002)` - `0xbb03126f`/`0x3b03126f` read back as **+/-0.0020000001** |
| `+0x1c` | atlas cell | `Psys_RandIntRange` into a per-`kind` table of cells; see [the atlas](#the-atlas-cloudgroup_buildatlasuvs-0x089322f8-90). Drawn **before** the phase and rate |

All three random draws happen **once, at display-list build time** (i.e. once
per boot, like the `Seed` re-roll `CloudGroup_Init` already documents), not
once per frame. `CloudGroup_Draw` then does exactly `phase += rate` every call
with no `dt` anywhere - a literal per-frame increment, the same "no scaling,
reproduced as shipped" treatment `exhaust.rs`'s `TRAIL_TAPER_RATE` gets.

**This retires the earlier "rate not pinned down" open item, but not in the
direction that item expected.** There is no single "the rate" to capture live -
every sprite gets its own draw from a fixed, narrow, symmetric range, refreshed
each time the display list is built. A live capture would have returned one
arbitrary sample, not a constant; the range itself is what a renderer needs,
and it is a static literal read directly off the instructions
(`vmul_s`/`vsin_s`/`vcos_s` play no role in generating it - `vcst_s(5)` is
`2/PI`, the VFPU's own radians -> quarter-turn conversion `vsin_s`/`vcos_s`
require, not a speed; see `docs/psp/allegrex-vfpu.md`).

`g_camera_roll` (`0x08ab10a8`, subtracted from the phase before the trig) is
not a second rate either: it is the camera's roll, written once per frame by
`Camera_SubmitScene` (`0x08878fe8`). See [`CloudGroup_Draw`](#cloudgroup_draw-0x0893280c)
above for what it does to the quad (92, live).

## `CloudGroup_CullOverlappingSprites` (`0x08932eac`) and `CloudGroup_SpritesOverlap` (`0x08932f98`)

**Confidence 85.** Before `CloudGroup_BuildDisplayList` bakes the sprite
buffer, `CloudGroup_CullOverlappingSprites` walks every pair of authored
records (`+0x184` is the authored count, `+0x18c` the authored array,
stride `0x20`) and marks a record dead (`+0x14` set to `-1`, decrementing
`+0x188`, the *drawn* count `CloudGroup_Draw` iterates) when
`CloudGroup_SpritesOverlap` returns true for it against an earlier one still
alive:

```c
// CloudGroup_SpritesOverlap(group, a, b):
threshold = (a.half_size + b.half_size) * (1.0 - group.overlap);
return threshold * threshold <= dot(a.position - b.position, a.position - b.position);
```

i.e. two sprites "overlap" (and the later one is culled) when their centres
are closer than `(sizeA + sizeB) * (1 - Overlap)` - `Overlap` `0.0` never
culls, `1.0` culls any pair at all, and `05_Track`'s authored `0.65` sits
between. **This is a pure function of the authored positions and sizes, no
randomness involved** - unlike the phase/rate/variant draws below, a
renderer reproducing this exactly would need only the same pairwise test, not
a live capture. `crates/fx/src/cloud.rs` does not currently reproduce it -
see its own doc comment.

## `CloudGroup_BuildDisplayList` (`0x08933ec4`) bakes one flat colour per sprite

The colour bake and its ramp input: **93** (2026-10-04). The mechanism and
the ramp's input are read, and every baked colour word on four boots was
reproduced from them exactly. The `names.tsv` rows for
`CloudGroup_BuildDisplayList` (85), `CloudGroup_SampleColourRamp` (80) and
`CloudGroup_CullOverlappingSprites` (85) keep their earlier confidences;
the reproduction would support raising them.

Contrary to a first read of `hi_colour`/`mid_colour`/`lo_colour`/`midpoint` as
a per-vertex gradient across the billboard quad, the baked vertex colour is
**one flat RGBA per sprite**, written into all six vertices of its quad.
`CloudGroup_BuildDisplayList` computes it by calling `CloudGroup_SampleColourRamp`
(`0x08932ba0`) twice - once at the sprite's world position with `y - half_size`,
once with `y + half_size` - and averaging the two results component-wise before
packing to a 32-bit colour.

`CloudGroup_SampleColourRamp` itself is a plain three-point piecewise-linear
lookup: breakpoints at `0.0`, `Midpoint`, and `1.0`, with values `LoColour`/
`LoAlpha`, `MidColour`/`(HiAlpha+LoAlpha)*0.5`, and `HiColour`/`HiAlpha`
respectively - so **`MidAlpha` is not an authored attribute at all**, it is
always the average of `HiAlpha` and `LoAlpha`, which is why
`CloudAttributes`/`clouds.md`'s own attribute table never lists one. The
lookup's fraction is clamped to `[0, 1]` exactly like a fog table's, and the
function signature and field layout (`+0x104`/`+0x114` as bounds, `+0x160..`
as an interpolation table with precomputed reciprocals) is structurally
identical to this project's own `Fog` interpolation - not a coincidence, given
`Fog_Disable`/`Fog_FindVolume` bracket the same draw.

**The input is height within the field.** `+0x104` and `+0x114` are the `y`
of the field's bounds that `CloudGroup_BuildField` writes (step 5 above):
the lowest `y - half` and the highest `y + half` over every authored record,
culled ones included. So `t = (y - min_y) / (max_y - min_y)`, clamped, and
`+0x17c` (a repeat period) is `0` on every shipped group, which skips the
wrap. Each channel of the average is multiplied by 255 and truncated, then
packed with red in the low byte (`A << 24 | B << 16 | G << 8 | R`), the GE's
8888 vertex colour.

## HD/Fury

Binary: `EBOOT.elf` (PS3, BCES-00664, the decrypted ELF of
[`ps3-hdfury-eu/README.md`](../ps3-hdfury-eu/README.md)). Read 2026-12-26.
HD draws its circuits from `.rcsmodel`, but the clouds stay in the circuit's
`.vex` tree with Pulse's class IDs.

### Census

| Disc | Circuits with clouds | Confidence |
| --- | --- | --- |
| HD/Fury (PS3) | `12_Sol_2` alone, both layouts: 15 `cloudGroup` (8 with a cube of their own), 85 `cloudCube` (56 `kind` 0, 29 `kind` 1) | 95 |
| Pulse PS2 (EU) | 6 groups, 8 cubes across the disc's `.wad` archives (the two audio archives hold no `.vex`) | 90 |
| Pure (PSP, both pressings) | two `.vex` files of `Data.wad` hold nodes that carry `SpriteRadius`, class `0x38b` (15 and 14, beside 29 of `0x38a` in each): Pure's own class IDs, not Pulse's | 85 that these are cloud groups |

The two seeds HD builds are authored: 7976 (overlap 0.8, `SpriteRadius` 6,
variation 0.5) and 9463 (overlap 0.75, radius 4 or 6, variation 0.25). No
chosen seed stands in. Pinned by
`hd_sol_2_authors_85_cubes_of_two_kinds_from_authored_seeds`
(`crates/vex/tests/cloud_ground_truth.rs`).

### Functions

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x002e9b40` | `CloudGroup_Init` | 90 | reads `Overlap` (`+0xec`), `Seed` (`+0xf0`, rolled 1..9999 if 0), `SpriteRadius` (`+0xe4`), `SpriteRadiusVar` (`+0xe8`), the three colours (`+0x1b0`, `+0x1c0`, `+0x1d0`) and `Midpoint` (`+0x1e4`); fills a 4x4 atlas table; builds the draw state; collects up to 32 cubes |
| `0x002e7f70` | `CloudCube_Init` | 80 | the cube's three axis lengths; record count is their product times 0.1 |
| `0x002e7c48` | `CloudCube_ScatterRecords` | 85 | x, y, z, half size per record, as Pulse |
| `0x002e9620` | `CloudGroup_BuildField` | 85 | count, reseed (`0x0028c700`, Pulse's buffer fill), scatter, overlap cull |
| `0x002e8d00` | `CloudGroup_BuildDisplayList` | 85 | colour ramp as Pulse; cell, phase and rate per `kind` |
| `0x002e8548` | `CloudGroup_Draw` | 85 | billboard, near fade, submit |

### The law where HD differs from Pulse

| Item | HD | Confidence |
| --- | --- | --- |
| Texture | `/data/tex/cloud/wipeout_clouds_c.gtf`, 512x512 DXT5, 4x4 atlas | 90 |
| Cells per `kind` (table `0x00766d00`) | kind 0: 0-3, kind 1: 4-9, kind 2: 10-15, kind 3: 0 | 90 |
| Phase and rate | kind 0 and 2 draw both, kind 1 a phase with rate 0, kind 3 a rate of +-pi/16 | 85 |
| Near fade | on view depth `d`: none drawn under 10, `(d - 10) / 70` up to 80, full past it | 90 |
| Shading | the program pair at `0x00928700` / `0x00927f00` is `texture * vertex colour`: no fog, no soft depth | 85 |
| Blend and depth | `PartRender` blend 3: source alpha over; alpha channel `(ZERO, ONE_MINUS_SRC_ALPHA)`, so a sprite erases the glow mask behind it; depth test `LEQUAL`, no depth write, no cull ([`particle-render.md`](../ps3-hdfury-eu/particle-render.md)) | 85 |
| Order | the particle queue (`0x002c4ad0`), after layers `0x4d0`/`0x4d3` and before `0x570`/`0x5b0` | 70 |

The overlap cull matches Pulse's in the disassembly, and the generator is
Pulse's `RANROT-B` (confidence 90). **Inherited from Pulse, unread on HD:** the
turn by camera roll minus phase (assumed).

**No visibility gate is applied on HD.** Ours builds the per-section partition
only for a circuit drawn from its `.vex`, so HD passes every section as visible
and all groups draw from everywhere. HD's `track.vex` does carry Pulse-shaped
section rows; whether its own walk reads them for clouds is unread.

**HD Zone modes draw no cloud** (`CloudLook::draws_in_zone`): no original Zone
frame of Sol 2 was compared, and HD's Zone draw of these nodes is unread.

Under the engine's colour rules the near-linear product is taken on the decoded
texel and the authored vertex colour (`crates/fx-render/shaders/cloud.wesl`,
`linear_vertex_colour`), then stored encoded.

### Against the original

Sol 2 17 % and 50 % and Sol 2 Reverse 67 %, the circuit tour's pairs, mean RGB
over a box on the bank and one on its edge (1920x1080 pixels). All six are
within 15 per channel; the sky was clear before.

| Pair, box | original | ours |
| --- | --- | --- |
| 17 %, bank 360x200+300+280 | 205 212 215 | 198 206 209 |
| 17 %, edge 200x160+1160+200 | 163 185 205 | 157 182 202 |
| 50 %, bank 320x180+80+260 | 208 215 216 | 196 205 208 |
| 50 %, edge 160x120+500+140 | 195 206 212 | 184 195 200 |
| Reverse 67 %, bank 300x160+340+180 | 213 222 224 | 213 221 224 |
| Reverse 67 %, edge 160x120+640+80 | 203 211 212 | 192 201 204 |

**Open differences.** Over all 144 HD tour places (2026-12-26) only Sol 2's
move; the other 132 are pixel-identical.

- At 50 % ours also hazes the sky beside the hovering saucer (box
  80x60+700+200: original 98 137 175, ours 173 188 198). Two sprites cover it,
  both `kind` 1 (rate 0, so no drift phase moves them), 69.6 and 101.5 units
  deep with half sizes 85 and 74.
- At 67 % (forward) ours draws two puffs the original does not, one over the
  station at the top left (a section 53 sprite 114.5 units deep, half size 39)
  and a white one below it. The place's mean grey error rises from 8.21 to
  9.97, the one place that gets worse by more than 0.5.

- **Reverse 67 % (rmse 0.147) cannot be reproduced from the pair (2026-12-27, `hd-obvious`).** The field is
  authored (another `CHOSEN_SEEDS` leaves the frame pixel-identical), but a `kind` 0 puff's roll is
  `phase + rate * draws since load`, and neither the pair nor its pause recorded the draw count. A scratch build swept 0 to
  9,000 draws in steps of 1,000, with the camera roll added, ignored and negated: the box `900x330+230+110` scores 0.113 to
  0.133 with no minimum. The next read is the sprite records themselves (`CloudGroup_Draw`, `0x002e8548`) in the same pause
  as a frame, which would also settle the assumed camera-roll term.

Section 53 is visible from the craft's section at both places (12 and 15) by
the `.vex` rows, so Pulse's gate would not remove either. HD's own gate is
unread, and why the original leaves those patches clear is not found
(confidence in any cause below 50).

The drift advances once per simulation tick and is drawn blended between the
previous tick and this one by the frame's draw alpha, on every title through
the one layer (`Layer::extend_vertices`), so it does not step at 60 Hz on a
faster display. A held race draws alpha 1.0 and cannot drift
(`the_cloud_drift_moves_between_ticks`, `crates/game/tests`).

### Frame cost

The three claim frames at 1920x1080 on an RX 7800 XT, release build,
`OAG_RENDER_GPU_BENCH=400`, three alternating rounds: the cloud draw's GPU span
is 0.161, 0.086 and 0.068 ms (17 %, 50 %, Reverse 67 %), and the race pass
grows by 0.160, 0.084 and 0.069 ms. `just bench-render hd` races another
circuit and draws no cloud, so it cannot measure this.

### The other titles

- **Omega:** checked, applies, not wired. `12_Sol_2`'s `track.vex` carries 8
  groups and 85 cubes and the disc ships `Wipeout_Clouds_C.gnf` (the reversed
  layout was not read). Omega's draw is unread, and the reader has no `.gnf`
  path.
- **2048:** checked, differs. Its `Sol_2` `track.vex` and reversed file (DLC
  pack 1) hold no cloud node.
- **Pulse PS2:** takes Pulse's look through the same data.
- **Pure:** ported. Sol 2 and Citta Nuova V author clouds under its own class ids
  and `Transform`; the original's drawn sprites match this page's build law
  ([`psp-pure-usa/clouds.md`](../psp-pure-usa/clouds.md)).

## Open

- **The puffs' roll rate on Pulse is unmeasured.** Each draw adds the sprite's rate once, and Pure
  draws its clouds 30 times a second ([`psp-pure-usa/clouds.md`](../psp-pure-usa/clouds.md), "The
  roll rate"). Ours assumes 60 for Pulse and HD (`CloudLook::draws_per_tick`); if Pulse also draws
  30, its puffs turn twice too fast. Read it off two GE dumps of one circuit as on Pure's page.
- **A matched frame, by shape and colour, not by mask (2026-10-12).** De
  Konstruct Black, craft placed at rest at `(-359, 8, 382)` facing
  `(0.985, -0.1, -0.13)` (track index about 3025 on `05_Track`, section 33;
  `psp-drive.py place` settled this time, 90 ticks), PPSSPP software renderer,
  960x544. The three groups' seeds were read from RAM (`group+0x70`: 3848,
  715, 8769) and ours was built with them (`CHOSEN_SEEDS` patched in a scratch
  build), then rendered `--pose-from` a `psp-trace.py --camera` row taken in
  the same pause. The level geometry lines up to the pixel, and the cloud puffs
  land on the same pixels with the same lumps and the same warm brown tone: over
  the 300x160 patch at `(620, 80)` holding both puffs, `magick compare
  -metric RMSE` reads `0.0053` (whole frame `0.11`, which is the HUD, the
  ship and the other lighting). So the field's scatter, cull and seeds, the
  atlas cell and its V orientation, the baked colour and the texel-by-colour
  combine all hold against pixels. **Not obtained: the original's own cloud
  mask by difference.** Zeroing vertex `+4` of `*(group+0x194)` while paused
  made no change (the buffer is rewritten by every `CloudGroup_Draw`), and
  writing a solid green into it at a breakpoint on the `Gu_CallList`
  (`0x08932a70`, `s2` = the buffer's end) and grabbing a burst of 40 frames
  afterwards showed no green either: the edit did not reach the picture by that
  route, cause not found. The craft also drifts within minutes of a placement
  (it crashed once), so `place`, the pose capture and the grab have to share one
  shell. The mask-by-difference route stays open for the combine's exact
  arithmetic; the match above is silhouette, position and tone.
- **`FUN_0891e988`'s two integer arguments are not identified.** Forwarded
  unchanged to `FUN_088111cc`; plausibly a `Gu_TexFunc`-shaped call given its
  position in the state list, not confirmed. It decides how the vertex colour
  combines with the texel, which only a picture can check.
- **The eight `FUN_`-named slots beyond update/submit/draw/init on both
  tables** (`+0x54`, `+0x6c`, `+0x74`, `+0x84`) - not decompiled at all.
- **`Seed` is rolled per boot.** Every shipped group leaves it unset, so the
  original takes `Psys_RandIntRange(1, 9999)` after reseeding from the
  clock-seeded `rand()`. No boot's field can be predicted, only reproduced
  once its seed is read. `oag_fx::cloud::CHOSEN_SEEDS` are one boot's
  three draws, chosen, not measured.
- **The shared particle stream is not reproduced.** Building a group reseeds
  the generator every emitter draws from. Ours gives each group its own
  generator ([ADR-0056](../../../architecture/adr/0056-a-render-side-port-of-the-particle-generator.md)).
- **Pure's clouds are not drawn** (see "The other titles"): map its class IDs
  from its own registrations and read its draw. PS2's draw is unread.
