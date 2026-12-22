# The Zone hull's light and side cells

EU v1.04, `/2048/eboot-vita-2048-eu-v104.elf`, 2026-12-22. All static; no live run of this lane. The hull is
`hdships/Zone/ship.rcsmodel` (patch `data2.psarc`), which every Zone race of the HD content flies, on Vineta K and
on Altima alike.

What was wrong in ours was not a gain. The hull drew without its own programs' terms (rim, cells), and it took a
sun that the original does not draw in a Zone race.

## The paint

`zoneship01.rcsmaterial`, race programs `#19` (technique `0x7728bf6c`) and `#16` (occlusion technique
`0x535e6e5c`). `T` is the diffuse texel, squared once. Confidence 85.

```text
out = (cube * diffuse + sun * occ + vertexLight) * T^2
    + rim
    + T.a * spec * lobe^SpecScale * occ
    + reflection * Refbrightness * T.a
rim = fresnelBase + (1 - fresnelBase) * (1 - sat(N.V))^5
```

- `rim` has no colour and no light factor. `fresnelBase` (param `0x743ea80b`) is 0.1234.
- `SpecScale` (`0x4232e459`) is 100. The normal is `zone_tp_1024_n`'s (sampler `0x436d3929`).
- `diffuse` is `g_light_probe_scale` (`0x8151961c`, 2.0, no writer found) times `Ship diffuse brightness`
  (`EnvInfo+0x45c`), slot `0x6b.y`. No stage colour and no highlight enters it. HD's probe tint has no counterpart.

## The side cells

`DG_zonelights1.rcsmaterial`, program `#21`. Confidence 85 for the program, 75 for what feeds `K`.

```text
mask = tex(Texture1, uv2.x + 0.4 * time, uv2.y - 0.09 * K)^2      dg_flasha
blue = tex(Texture2, uv2.x + 0.09 * K,   uv2.y)^2                 dg_flash3
P    = Emissive^2 + C + mask * (blue - C)
out  = P * (light + 1),  alpha = Bloom
```

`C` (`Constant2`) is 0 and `Bloom` (`0xf8f3ade0`) is 3.0. The blend multiplies by the alpha, so a cell shows three
times its picture. The cells are emissive: `light + 1` never falls under 1.

`K` is `DamageRange` (string `0x81511f1c`), registered at `0x811b731c` and `0x811b73de` with the ship's field
`+0x5f94`. `Ship_SetShield` (`0x811bb524`) writes the field near `0x811bb600`, in a Zone race only, as
`round((100 - shield) * 0.1)`. The rounding import (`SceLibm` NID `0xCD7C05BD`) is not identified.

**Open: ours draws `K` = 0, a full shield.** Five of the six pairs have shield 100. `zone-dlc-vineta-k-z5` has 34, so
its `K` is 6 or 7 and part of its cells is dark. The live shield has to reach the hull's uniforms in the scene.
HD's chosen `K` = 6 (`hd-ship-materials.md`) may be the same law; its live values 6.0 and 7.0 are whole numbers.

## The two maps

The sun-occlusion tile and the probe reflection row are not drawn in a Zone race. Confidence 78.

- `ShipSunOcclusion_DrawAll` (`0x8102d92a`) returns when the Zone byte `0x816a4d80` is set. The frame function
  (`0x8101bc7a`) tests the same byte.
- The reflection pass (`FUN_81020d96`, called at `0x8101c54a`) runs only while `g_RaceMode` (`0x8153fd24`) is not 6.
- Both targets are created once at boot (`0x8103fe72`, `0x8103455c`) with no clear. The clear value 1.0 that Zone
  sets (`0x816a1b90`, written at `0x81030902`) is read only by the pass that Zone skips.

So on a fresh boot `occ` and `reflection` read 0. After an ordinary race the targets would still hold that race's
picture; ours does not copy that. The pairs support 0: with both terms on, ours' hull washes out to white.

This is `ZoneFrame::hull_maps_drawn`, false on 2048.

## The lettering

`basicalpha.rcsmaterial` on `Team.gxt` outputs the texel's alpha as coverage (confidence 85). Its programs `#10` and
`#11` draw the shadow map's caster, whose output is a constant, so the lane reader skips those two. Before that it
refused the file, and the coverage fell to the red lane: a white patch instead of letters.

The ordinary HD-lineage hulls name the same material, and the same programs decide them (2026-12-22). Of 2048's
models, only hulls under `hdships` use it: Feisar, Icaras and Mirage (ship and LODs) and the Zone hull (ship, wreck,
`Zoneship_dead`). No circuit and no 2048-native craft does, and the other HD-lineage teams name no `basicalpha` file.

| Hull | Picture | What the alpha lane changes |
| --- | --- | --- |
| Feisar | `feisar_glass.gxt` | the rear panels' badge, stencil row and triangle show, as in the Vita3K frames |
| Icaras | `icarashd_grill_512.gxt` | a few hundred edge pixels at most on an 800x600 model view |
| Mirage | `mirage_hud.gxt` | the same, under the canopy |
| Zone wreck, `Zoneship_dead` | `team.gxt`, `zone_glass.gxt` | a white patch reading "Blank" (the picture before any livery) is gone |

On the 14 ordinary Time Trial pairs that show Feisar, the frames differ from the red lane only at the hull and at
opponents ahead. RMSE in the hull box (`x 370..590, y 260..544`) moves by 0.0008 at most, either way: the badge is a
small dark shape, and the two hull poses differ by some pixels. The picture is the evidence, not that figure. No
original frame of Icaras, Mirage or a wreck was compared.

**Omega: checked, differs.** Its builder already puts every material on the alpha lane, so this reader is skipped
there and nothing moves. Its GCN `basicalpha` programs were not read.

## Against the pairs

960x544. The hull figures are RMSE in `x 370..590, y 260..544`. "Pose out" first fits ours to the original by one scale
and shift, since the two cameras differ; the dlc z5 fit is the least sure (scale 0.78). Cells are display medians.

| Pair | Frame before | after | Hull before | after | Pose out before | after | Cells, original | Cells, ours |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| dlc z5 | 0.289 | 0.291 | 0.405 | 0.416 | 0.281 | 0.125 | 165 246 255 | 176 255 255 |
| z2 | 0.218 | 0.215 | 0.326 | 0.309 | 0.204 | 0.088 | 184 255 255 | 145 255 255 |
| z3 | 0.226 | 0.219 | 0.294 | 0.246 | 0.314 | 0.108 | 159 255 255 | 154 255 255 |
| z6 | 0.325 | 0.324 | 0.290 | 0.278 | 0.318 | 0.086 | 141 255 255 | 140 255 255 |
| z8 | 0.265 | 0.261 | 0.341 | 0.316 | 0.322 | 0.091 | 123 245 255 | 139 255 255 |
| z12 | 0.244 | 0.241 | 0.331 | 0.317 | 0.333 | 0.130 | 177 255 255 | 163 255 255 |

Before, the cells were black. The dlc z5 frame reads 0.002 worse.

Panel points, the median of 7x7 display pixels at one place on the hull, ours found through the same fit:

| Pair | Point | Original | Before | After |
| --- | --- | --- | --- | --- |
| dlc z5 | wing | 221 251 226 | 255 255 255 | 236 255 240 |
| dlc z5 | body L | 205 238 211 | 255 255 252 | 207 239 211 |
| dlc z5 | body R | 208 240 214 | 162 196 166 | 209 239 212 |
| dlc z5 | canopy | 217 250 226 | 255 255 255 | 227 255 234 |
| z2 | wing | 242 255 255 | 232 255 246 | 245 255 255 |
| z2 | body L | 234 255 251 | 241 255 255 | 235 255 254 |
| z2 | body R | 203 235 212 | 255 255 255 | 210 244 224 |
| z2 | canopy | 234 255 249 | 255 255 255 | 238 255 255 |
| z3 | wing | 154 190 187 | 101 143 138 | 158 196 192 |
| z3 | body L | 141 179 178 | 101 143 140 | 145 184 181 |
| z3 | body R | 157 205 240 | 100 142 139 | 148 187 185 |
| z3 | canopy | 155 198 203 | 147 209 221 | 156 199 195 |
| z6 | wing | 140 166 168 | 81 115 117 | 144 172 174 |
| z6 | body L | 125 151 154 | 80 114 116 | 127 156 158 |
| z6 | body R | 124 151 152 | 83 118 122 | 127 155 159 |
| z6 | canopy | 130 159 162 | 118 167 184 | 136 168 171 |
| z8 | wing | 133 157 158 | 79 114 114 | 142 170 170 |
| z8 | body L | 119 142 145 | 77 112 113 | 125 153 154 |
| z8 | body R | 129 154 156 | 78 114 113 | 129 158 158 |
| z8 | canopy | 127 151 152 | 105 151 164 | 128 158 158 |
| z12 | wing | 205 228 206 | 134 167 148 | 198 231 212 |
| z12 | body L | 189 214 192 | 132 166 146 | 178 212 192 |
| z12 | body R | 196 221 198 | 128 160 143 | 178 211 193 |
| z12 | canopy | 198 224 202 | 190 240 234 | 183 218 201 |

The original adds a blue light on some panels beside the engine (z3 `body R`, 205 240 against 187 185). Ours has none;
its source was not read.

## A native circuit's probes

`Environment_LoadTrackProbes` (`0x81030dde`) asks for the file that does not ship only where `GameMode_IsZoneFamily`
(`0x8100188e`, call `0x81030e96`) is true. An HD or Fury Campaign cell is mode 6, outside that family
([zone-craft.md](zone-craft.md)), so it loads the circuit's own `track.probes`, on Altima too. Confidence 90: the
gate is read, and the four Altima pairs agree. All four are HD Campaign cells.

Ours gave such a cell no probes, and lit its hull with the sun instead. With the probes and without the sun the
panels take the original's grey at all four stages, dark at z5 and light at z7. This also supports "The two maps" on a
second circuit. Altima flies the same hull file, so nothing else separates the circuits.

| Pair | Frame before | after | Hull `x 370..590, y 260..544` before | after |
| --- | --- | --- | --- | --- |
| z0 | 0.228 | 0.214 | 0.320 | 0.222 |
| z2 | 0.232 | 0.231 | 0.275 | 0.264 |
| z5 | 0.225 | 0.207 | 0.357 | 0.252 |
| z7 | 0.175 | 0.170 | 0.299 | 0.279 |

A native Zone race outside the campaign still takes the sun in ours: it binds no probe row, which is where the hull
reads that the maps are not drawn. No original frame of one exists.

## Omega and HD

- **Omega: checked, applies, not wired.** Its `hdships/Zone` names `zoneship01` and `dg_zonelights1`. The compiled
  programs bind `fresnelBase`, `Refbrightness` and `SpecScale`, and `DamageRange`, `Constant2`, `time` and `Bloom`.
  They take `shCoeffs` in place of the cube. Their arithmetic was not read, nor whether Omega draws the two maps in a
  Zone race. The string `DamageRange` is not in its v1.07 executable, so its writer is not found by name.
- **HD: checked, differs.** HD keeps its probe tint and its maps
  ([zone-hull-light.md](../ps3-hdfury-eu/zone-hull-light.md)).

Tests: `psp2_zone_hull_ground_truth` (the Zone hull, and every `basicalpha` hull draw), `zone_fallback_ground_truth`, `vita_hull_albedo_lit_path`.
