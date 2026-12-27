# HD's spot-light shadow maps: the craft a lamp touches, as depth from the lamp

2026-12-27. The road's spot programs multiply each lamp by a shadow factor
([hd-spot-lights.md](../../../rendering/hd-spot-lights.md), "The program's sum"). This page is where
that factor comes from: which lamps have a map, who casts into it, and how it is compared.

Two sources: the code of `EBOOT-ps3-hdfury-eu.elf`, and the RSX command stream of one frame of the
running original at Chenghou Project Reverse, 50 % of the lap. Where both agree the score is above
the static cap of 84.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0040ffe0` | `Shadow_RenderSpotShadowMaps` | 85 |
| `0x0040f3d8` | `Shadow_CreateSpotMaps` | 80 |
| `0x0040f7b0` | `SpotLight_PickForModel` | 82 |
| `0x00410f70` | `SpotLight_UpdateVisible` | 82 |
| `0x00410988` | `SpotLight_BuildMatrices` | 80 |

`Shadow_RenderSpotShadowMaps` is the run function of `Job RenderSpotShadowMaps` (string
`0x007b1080`): most-derived vtable `0x0086c8b0`, slot 3 OPD `0x0088b840`, trampoline `0x006cdea0`.

## Which lamps are in view (confidence 82)

`Scene_PrepareFrame` calls `SpotLight_UpdateVisible` at `0x003abb70` with the view's frustum and a
point, the vector at `+0x100` of its view block. For each authored lamp it clears the caster list
(`+0x104 = 0xffff`), the map (`+0x100 = 0`) and the visibility bit (`+0xf4` bit 0), tests the lamp's
sphere, and for one that passes stores the squared distance to that point (`+0x4108`), appends the
lamp to the visible list (`+0x8e74`, count `+0x8e70`) and rebuilds its matrices. The list is then
sorted by the comparator `0x006d5518`, which answers whether the first distance is the smaller:
**nearest first**. That the point is the camera's eye is inferred from the code around it, 65.

## The projection (confidence 90)

`SpotLight_BuildMatrices` makes the lamp's clip matrix through `0x005a2a08` as a perspective of the
authored cone angle (`+0xe0` word 2), aspect 1, **near plane 1 and far plane the outer radius**
(`+0xe0` word 0), then the cookie matrix `+0x40` as that times `(0.5, -0.5, 0.5)` and a half, and
the six planes at `+0x80`. A bias `[0x00f5b930] / outer` joins the depth row; it is **0** in the
frame read, whose constant row is `(-0.5, -0.5, -1.03448, -1.0)`: `30 / 29` exactly, the unbiased
value for near 1 and far 30.

The matrix the disc authors has the same first, second and fourth columns and another depth column
(a near plane of about 0.005), which the engine overwrites. So depth comes from `w` alone:

    depth = outer / (outer - 1) * (1 - 1 / q.w)

## Which lamps a craft takes (confidence 82)

`0x003e9660` runs once per frame over the craft whose sphere is in the view frustum (a craft
outside it is skipped at `0x003e98a8`), and calls `SpotLight_PickForModel` for one with flag 8 of
model `+0xe4`; `0x003e63c0` does the same for the front end's model. The pick walks the visible
lamps nearest first and takes one where

- the sphere at model `+0xd0` is within `outer + radius` of the lamp, and
- it is not outside the lamp's six planes (skipped where record `+0xf0` is set; it is 0 in every
  record of Metropia and Chenghou Project Reverse),

stopping at **two**, where the circuit has its lights on
([hd-spot-lights.md](../../../rendering/hd-spot-lights.md), "A circuit can switch its lights off"). The count goes to model `+0x100` and the lamps to `+0x104`. With flag 2 the
craft is also linked into each taken lamp's caster list. A live craft's flags are `0x1c8b`
([shadow-model-maps.md](shadow-model-maps.md)), which has both: **a craft casts into the lamps that
light it**.

A second pool of lights made at run time (records at `+0x4510`, count `+0x4004`) is walked first,
two at most, one total of two. What fills it is not read, and nothing in a Time Trial frame did.

Chunks can cast too, under render-block flag `0x40` (`0x003ff2cc`, `0x0040aba0`), which no chunk of
the ten circuits with a table sets, so scenery never does.

## The maps (confidence 88)

`Shadow_CreateSpotMaps` makes eight linear `DEPTH16` targets with the sides at `0x0076a100`:
**1024, 512, 256, 128, 32, 32, 32, 32**, and a 2x2 white one every lamp without a map binds.
`Shadow_RenderSpotShadowMaps` walks the visible lamps nearest first, skips a lamp with an empty
caster list, and gives the next map to each other lamp, eight at most. Per map: colour mask off,
depth cleared to far, `SET_CULL_FACE` `0x404` (**front faces culled**, so the map holds a craft's far
side), depth test less-or-equal, no polygon offset, then every craft of the list with its own model
matrix. In the frame read that is 38 draws (108 to 145) into the 1024 map at `0x2387600`, ahead of
the scene.

## The compare (confidence 88)

The programs sample the map with `TXP` through the cookie's own coordinate. Sampler state of the
draws in the frame: address `0x60030303` (clamp to edge, depth function `GEQUAL`, so a point is lit
where the texel is at least its depth), filter `0x02062000` (linear), no bias. The hardware compares
each of the four texels first and filters the answers. The result multiplies the attenuation, so it
takes away the lamp's diffuse and its specular and nothing else: the sun, the ambient and the
lightmap keep lighting the shadow. The craft's hull reads the same map with the same compare
([hd-spot-lights.md](../../../rendering/hd-spot-lights.md), "The craft's hull").

## Here

`oag_raceplay::spot_lights` picks the lamps, `oag_render::shadow::lamp` draws them and
`shaders/spot_light.wesl` compares. **Ours**: the eight maps are squares of one layer, since the
scene's bind group already holds the sixteen sampled textures WebGPU promises, and they hold 32 bits
a texel. The sides scale with the shadow resolution setting; at its `original` step they are the
original's.

What a view pays, counted on 2026-12-27: one pass and the craft's opaque ranges, 30 draws at the
Chenghou pose (AG Systems) and 24 at Metropia's (Assegai), where the original's frame has 38. A
grid start on Metropia, no craft under a lamp, records no pass. Two seats under neighbouring
Chenghou lamps draw 59 each, both craft being in both views.

## Against the original

Mean grey at 1920x1080, on 2026-12-27, the craft held at the original's pose:

| Place and box | Original | No shadow | Ours |
| --- | --- | --- | --- |
| Metropia lap-83, shadow on the white line `990,960-1040,1000` | 36.0 | 86.0 | 35.5 |
| Metropia lap-83, shadow on the dark road `985,930-1020,950` | 11.1 | 33.6 | 11.2 |
| Metropia lap-83, orange beside it `1165,1000-1200,1040` | 122.3 | 123.9 | 122.8 |
| Chenghou Project Reverse lap-50, shadow `940,1000-1060,1060` | 27.7 | 98.1 | 28.2 |
| Chenghou Project Reverse lap-50, its near end `940,935-1040,965` | 27.1 | 99.8 | 27.5 |

The first two and the fourth are a disc test (`crates/game/tests/hd_spot_road_ground_truth.rs`).

## The other titles

**2048 and Omega: checked, differs.** Neither ships a spot table or a spot program
([hd-spot-lights.md](../../../rendering/hd-spot-lights.md), "The other titles"), so no lamp has a
map to draw.
