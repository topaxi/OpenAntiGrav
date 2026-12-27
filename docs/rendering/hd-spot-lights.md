# Wipeout HD's spot lights

HD's lit race programs add authored spot lights to the track, walls and barriers. The disc ships
the lights, which chunks take them and the picture each one projects; the engine draws all three.
Read on 2026-12-27.

## What the disc ships (confidence 85)

- The circuit's `.rcsmodel` header word `+0x28` points at `{count +8, records +0xc}`; each record
  is 0x120 bytes: position `+0x00`, colour `+0x30`, the world-to-cookie matrix `+0x40` (row
  vector, `uv = q.xy / q.w`, lit only where `q.w > 0`), outer radius and `1 / (outer - inner)` at
  `+0xe0`, the cookie's path at `+0xf8`, and the `wospot` vex node's identifier at `+0x118`.
- A chunk's render block lists the lights it takes: count at `+0x08`, record indices at `+0x0c`.
  The draw keeps at most two (`FUN_003fdae8`, `0x003ff23c`-`0x003ff3f8`).
- Disc-wide: 50 records, listed by 669 chunks, no index past its table. Metropia has 3 records and
  108 listing chunks, Chenghou Project Reverse 10 and 47
  (`crates/rcs/tests/rcsmodel_ground_truth.rs`).
- The cookie is a 512x512 DXT1 radial grey disc (`spot_single_01.gtf`), authored per circuit.

## Colour (confidence 80)

Each frame `FUN_00410f70` (called by the scene's frame preparation at `0x003aa888`) sets each
light's colour to the authored colour times `Lighting.Spotlight colour scale`, and its `w` to
`Lighting.Spotlight specular scale`. Both are per circuit: 2.0 on Metropia, 0.8 on Chenghou
Project, specular 1.0 on both.

## The program's sum (confidence 85)

Read from the `Spot1SVC0` and `Spot2SVC1` fragment blocks of `diffuse_normal_specular`
(`SpotN` in a variant's name is the number of lights it samples):

    l = normalize(light - P)
    S = cookie(P) * colour * (q.w >= 0) * atten * shadow
    diffuse  += S * sat(N.l)                          (the pre-albedo sum)
    specular += S * colour.w * sat(N.h)^32 * sat(8 N.l)   (under the gloss alpha, as the sun's is)

### The distance the program reads

The program normalises the direction to the light and only then takes its length (`DIVSQ` at
`@0x1e`, `DP3` at `@0x21`, `RSQ` at `@0x24` and `RCP` at `@0x2d` in the one-light block; both
lights of the two-light block do the same). The distance is therefore 1, and
`atten = sat((outer - 1) / (outer - inner))`, which is 1 for every authored light. **The radii
never dim a surface**; the cone and the cookie bound the light. The engine does the same.

A measured control: with the radius applied as authored, Metropia's lap-83 picture loses the
right half of the lit road that the original draws; with the distance at 1 it matches.

### Which lights a draw takes

Read on 2026-12-27 from the HD EU executable, confidence 85.

- A chunk's render block lists at most two lights on every circuit that has any (census of all
  ten `.rcsmodel` files with a table: lists of one or two, none longer).
- Once a frame `0x00410f70` tests a sphere for each light against the view frustum
  (`0x005bd0d8`) and sets bit 0 of the record's `+0xf4` where it passes. The sphere is centred on
  the light with radius `outer / cos(angle / 2)`, `outer` and `angle` being words 0 and 2 of
  `+0xe0` (`cos` is `0x0042fbf0` with `r4 = 1`, the 0.5 is at `0x007b4560`).
- `0x003fdae8` then walks the chunk's list and skips a light whose bit is clear
  (`0x003ff2a0`-`0x003ff2ac`), stopping at two.

So a light behind the camera lights nothing, even on road ahead that lists it, which matters
because no distance term would otherwise dim it (below). The same function has a second path for
chunks whose light-block flag has bit `0x80` or `0x40`, testing spheres against the chunk's
bounds. No chunk, lit or unlit, sets either bit in any of the ten `.rcsmodel` files that carry a spot
table. Not read further.

Wired as a per-view mask. On the 144 HD tour poses it changes no pixel (2026-12-27): no light
whose sphere misses the view reaches anything drawn at those poses. A mask forced to zero does
remove the light, so the word reaches the shader.

### What does not fit yet

Lit surfaces read about 1.3 times the original's at Metropia lap-83: mean grey 189 against 140 on
the right barrier near the craft, 106 against 82 on the lit road and wall to the left. No cause is
read, and nothing is tuned to close it.

At Chenghou Project Reverse lap-50 the road tens of units ahead stays brighter than the original's
(mean grey 62 against 43 far, 32 against 21 mid). Lights 6 and 7 there are about 47 and 86 units
from the craft and, with the distance at 1, reach the road they are listed on. The program gives no
distance term to explain the fade; the cookie, the cone and the per-light shadow map are the
places left to read.

Moa Therma Reverse lap-50 is worse with the light than without (mean grey 7.07 to 11.12): ours
lights a wall panel and a strip of road beside the craft that the original leaves dark. The one
light there is 78 units away, inside its radius and the view. The per-light shadow map, not drawn
here, is the unread candidate.

## What is ours

Vertices carry the chunk's two indices in the `quake` lane (`oag_mesh::mesh::spot_bound`); the
table is a uniform of up to 32 lights plus the cookie's authored 64x64 mip
(`oag_mesh_render::mesh_render::spot_table`). The level is chosen, not measured.

## Not drawn yet

- **The craft's shadow from a spot light.** The `shadow` factor above is a per-light shadow map
  that only craft cast (`RenderSpotShadowMaps`); the engine takes it as 1.
- The per-frame visibility test on each light (record `+0xf4`), which only skips lights off screen,
  and the sphere test that chunks with render-block flags `0xC0` make (no such chunk on Metropia
  or Chenghou).

## The other titles

- **2048 and Omega: checked, differs.** Their materials name shader parameters as strings, and no
  `textureSpot*` or `Spot0` name occurs in any of 2048's 2,452 `.rcsmaterial` and 1,174
  `.rcsmodel` files or Omega's 23,697 and 1,272 (a `fogColour` control is found in them). Both
  executables (`eboot-vita-2048-eu-v104`, `eboot-ps4-omega-eu-v107`) keep a `SpotLight` class
  string whose use is not read. Nothing is wired for them.

The craft's own hull takes no spot light here: ship chunks list none. Whether the original's hull
programs sample them is not read.
