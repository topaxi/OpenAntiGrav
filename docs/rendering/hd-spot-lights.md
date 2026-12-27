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

## Colour: only the first record is scaled (confidence 90)

`Lighting.Spotlight colour scale` (2.0 on Metropia and Moa Therma, 0.8 on Chenghou Project, 1.0 on
Anulpha Pass) reaches **record 0 of the circuit's table and no other**. `FUN_00410f70` runs each
frame and, per record, multiplies the colour in place by the previous scale's inverse (one global
at `+0x8d10`, loaded at `0x00411bcc`) and by the current scale, then stores `1 / scale` back to
that global (`0x00411d24`) inside the loop (`0x00411b80`-`0x00411db0`). Record 0 takes the global
the last frame left, which cancels; every later record takes the value its predecessor just
stored, which cancels too. The one write that does not cancel is record 0's on the first frame,
where the global still holds 1. The same pass writes `Lighting.Spotlight specular scale` into
every record's `w`.

Read on the running original on 2026-12-27:

| Circuit | Record 0 in RAM | Later records | Disc |
| --- | --- | --- | --- |
| Chenghou Project Reverse | (0.68, 0.664, 0.64) | (0.85, 0.83, 0.80), all nine | (0.85, 0.83, 0.80), all ten |
| Moa Therma Reverse | 1.44 grey | none | 0.72 grey |

The colour constant patched into the Chenghou frame's spot programs is (0.85, 0.82994, 0.79985)
for lamp 5.

The global outlives a circuit, so after a race on another circuit record 0 would take
`scale / previous scale`. The engine reproduces the first race after boot.

## The cookie is decoded (confidence 90)

The spot programs' cookie sampler has `SET_TEXTURE_ADDRESS` `0x60750505`: the gamma nibble (bits
20-23) is 7, so the hardware decodes R, G and B from sRGB before filtering, as it does for the
albedo (`0x60710101`). A texel of 148 of 255 therefore throws 0.30 of the light, not 0.58. The
block the shader reads holds the decoded value in 16 bits
(`oag_mesh_render::mesh_render::spot_table`).

## A circuit can switch its lights off (confidence 92)

`Lighting.Enable dynamic lights` is the byte `+0x59b` of the settings block: `EnvSettings_GetOrCreate`
defaults it to 1 (`0x003a98ac`) and registers it there (`0x003a9b38`, name slot `0x008b7038` ->
`0x007b04f8`). `Ship_DrawModels` reads it at `0x003ea4a4` and `0x003ea91c` and takes a lamp count of
zero where it is 0; `Scene_PrepareFrame` branches on it at `0x003abe18`.

Of the disc's circuits only **Moa Therma** authors 0, in both directions. It ships one light, 5,816
road and 504 mag strip vertices list it, it passes the view test on the running game (`+0xf4` bit
0), and at Moa Therma Reverse lap-50 no program of the original frame's 900 draws samples a cookie.
Painting the lamp (80, 0, 0) there adds no red to the picture. The engine drops the set at load, so
the circuit builds no lamp map either.

The mag strip has no rule of its own: Metropia's lists its lamps like any other chunk (640
vertices) and is lit by them (confidence 90). Mean grey at Metropia lap-50, the strip ahead:

| Patch | Original | Strip unlit | Ours |
| --- | --- | --- | --- |
| `900,430-1020,480` | 57.3 | 31.7 | 58.0 |
| `900,485-1020,535` | 46.2 | 29.9 | 47.1 |
| `920,310-1000,350` | 86.6 | 38.9 | 87.3 |

## The program's sum (confidence 85)

Read from the `Spot1SVC0` and `Spot2SVC1` fragment blocks of `diffuse_normal_specular`
(`SpotN` in a variant's name is the number of lights it samples):

    l = normalize(light - P)
    S = linear(cookie(P)) * colour * (q.w >= 0) * atten * shadow     (shadow: 1 with no map)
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

### Against the original

Mean grey of a patch of each frame, at 1920x1080, on 2026-12-27:

| Place and patch | Original | No spot light | Ours |
| --- | --- | --- | --- |
| Metropia lap-83, road left | 78 | 23 | 79 |
| Metropia lap-83, road right | 79 | 33 | 80 |
| Metropia lap-83, right barrier | 73 | 20 | 74 |
| Chenghou Project Reverse lap-50, road left | 88 | 30 | 88 |
| Chenghou Project Reverse lap-50, road right | 78 | 29 | 77 |
| Chenghou Project Reverse lap-50, road ahead | 49 | 54 | 50 |

The four road patches beside the craft are a disc test (`crates/game/tests/hd_spot_road_ground_truth.rs`).

Over the 144 HD tour places, six move by more than 0.3 mean-grey error and none ends further
from the original than it was without the light by more than 0.05. Metropia lap-83 goes from 32.0 to 8.9,
Chenghou Project Reverse lap-50 from 17.3 to 3.8. The craft's shadow, its hull light and the lit mag
strip then move five, all closer: Chenghou Project Reverse lap-50 3.75 to 1.90, Metropia lap-50 7.03
to 5.64, Metropia lap-83 8.86 to 8.13, Chenghou Project lap-83 2.41 to 2.13, Anulpha Pass Reverse
lap-83 8.63 to 8.40.

## What is ours

Vertices carry the chunk's two indices in the `quake` lane (`oag_mesh::mesh::spot_bound`); the
table is a uniform of up to 32 lights plus the cookie's authored 64x64 mip
(`oag_mesh_render::mesh_render::spot_table`). The level is chosen, not measured.

## A race no lamp can reach compiles the lamps out

`spot_sum` sits in the shared mesh shader behind a run-time count, so a title without lamps paid
for it. The `spot_lamps` override (on by default) is off where the title has no lamps
(`oag_title::Looks::spot_lamps`, HD's alone) and the circuit's model carries no table. It is a
title's fact and not a circuit's: the load asks for the craft pipelines before the circuit is
read, and both passes must ask for the same ones. So HD's lampless circuits and Moa Therma keep
the code.

Whole-race `gpu_us` p50 at 1280x720, 3000 ticks, RX 7800 XT (RADV), 2026-12-27, lowest / median
of rounds alternating the binaries. "Before" is `d1b2bce39c` (no lamps), "lamps" is
`eeefcc1fbc`, "compiled out" adds the switch:

| Title | Rounds | Before | Lamps | Compiled out |
| --- | --- | --- | --- | --- |
| Omega | 4 | 432.6 / 441.4 | 458.6 / 462.1 | 434.1 / 443.9 |
| 2048 | 15 | 502.8 / 532.8 | 531.6 / 567.6 | 519.3 / 542.8 |
| Pulse | 6 | 239.2 / 241.6 | 243.1 / 243.4 | 243.2 / 243.5 |
| Pure | 6 | 164.1 / 164.9 | 166.0 / 166.1 | 165.8 / 166.0 |

The same switch with the `shade.wesl` change for Tech De Ra's cloud, heat haze and
`lambert_spec` programs also reverted, in separate sessions:

| Title | Rounds | Before | Compiled out, that change reverted |
| --- | --- | --- | --- |
| 2048 | 15 | 499.5 / 517.9 | 500.3 / 516.9 |
| Pulse | 6 | 241.3 / 241.8 | 241.4 / 242.0 |
| Pure | 6 | 163.8 / 164.7 | 163.2 / 164.1 |

The sessions ran on a loaded machine (load average 5 to 30), so compare within a row. What 2048,
Pulse and Pure keep above "before" is therefore that later shader change, not the lamps. It now
compiles out of the pipelines that cannot take it (`docs/architecture/load-time.md`, "A
circuit-only program compiles out of the other pipelines"). The unused uniform at binding 20 and
the `glow` varying's second lane cost nothing that shows. HD is unchanged by the switch (788.2 /
790.1 against 785.0 / 793.0 on a build that has the lamps, four rounds).

The frames of Pulse (PSP and PS2), Pure, HD (two circuits), 2048 and Omega at tick 900 are
pixel-identical with and without it.

## The craft's shadow from a lamp

The `shadow` factor in the sum is a depth map of the craft under the lamp, drawn from the lamp. The
law, its addresses and the boxes against the original are on
[spot-shadow-maps.md](../ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md).

- One map for each of the eight lamps nearest the camera that hold a craft, sides 1024, 512, 256,
  128 and four of 32, as squares of one layer of the scene's depth array
  (`oag_render::shadow::lamp`). A circuit without a lamp builds no such layer.
- Which lamps depends on the view, so each view of a split screen draws its own maps ahead of its
  own submission (`crates/raceplay/src/scene/frame/lamp_shadow.rs`). A 3D frame's second eye reads
  the first's.
- A view with no craft under a lamp in view records no pass. With one, it draws each such craft's
  opaque ranges once per lamp, two lamps at most.
- The maps follow the shadow setting: drawn under `original` and `mapped`, not under `off` or
  `blob`.
- **Scenery casts nothing.** The original gives a chunk a lamp's map only under render-block flag
  `0x40`, which no chunk of the ten circuits with a table sets ("Which lights a draw takes").

## The craft's hull (confidence 88)

Ship chunks list no lamp. The craft as a whole takes up to two, the ones it casts into, picked per
frame ([spot-shadow-maps.md](../ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md), "Which lamps a
craft takes"). `Ship_DrawModels` (`0x003ea368`) reads their count from model `+0x100`, puts it in
the program variant (`<< 3`) and sets each lamp's position, projection, colour, falloff, cookie and
shadow map. In the Chenghou frame 17 hull draws run 14 programs that sample a cookie and a lamp
map.

Read from one of them, a one-lamp `HalfBrightIBL` hull block of that frame:

    S         = linear(cookie(P)) * colour * (q.w > 0) * atten * shadow
    diffuse  += S * sat(N.l)                     beside the probe and the sun
    specular += S * colour.w * sat(N.h)^e * sat(8 N.l)
    out       = vertex colour * (albedo * diffuse + albedo.a * specular)

It is the road's law with one difference: `e` is the material's own exponent (160 in this block,
the one its sun term uses), where the road's blocks hold 32. The lamp's map holds the craft itself,
so a wing shadows the fuselage.

The engine writes the craft's two lamps into the header of the hull's own copy of the table, once
per view. The hull takes the light under every shadow setting.

| Place and patch | Original | No spot light | Ours |
| --- | --- | --- | --- |
| Metropia lap-83, left wing `850,630-880,680` | 81.3 | 47.3 | 81.8 |
| Metropia lap-83, right wing `1015,640-1045,690` | 95.2 | 54.6 | 97.5 |
| Metropia lap-83, body `925,740-970,780` | 76.5 | 49.8 | 77.7 |
| Chenghou Project Reverse lap-50, left wing `780,750-850,800` | 90.3 | 36.1 | 89.0 |
| Chenghou Project Reverse lap-50, right wing `1070,750-1140,800` | 77.0 | 33.6 | 77.6 |
| Chenghou Project Reverse lap-50, nose `900,640-940,660` | 84.0 | 47.2 | 100.6 |

**The nose is not the lamp's error.** At Chenghou the sun lights the right side of our craft and
its nose inside the tunnel, with the lamp or without, and does not in the original. That is the
sun mask of the hull, not read further here.

## The other titles

- **2048 and Omega: checked, differs.** Their materials name shader parameters as strings, and no
  `textureSpot*` or `Spot0` name occurs in any of 2048's 2,452 `.rcsmaterial` and 1,174
  `.rcsmodel` files or Omega's 23,697 and 1,272 (a `fogColour` control is found in them). Both
  executables (`eboot-vita-2048-eu-v104`, `eboot-ps4-omega-eu-v107`) keep a `SpotLight` class
  string whose use is not read. Nothing is wired for them, and the colour, cookie and switch
  laws above have no table to act on there.
