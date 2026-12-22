---
status: re-first
titles: [2048, omega]
updated: 2026-12-22
summary: "Altima's violet run-off band: the param-table writer is the sun upload, so find what else lights fc18 there"
size: M (20)
difficulty: medium (60)
---

# 2048's `liveLighting0` is not always the sun: the violet band on Altima

2026-11-19, lane `2048-leftovers`. Evidence and numbers:
[gxp.md](../../docs/formats/gxp.md), "`fc16_phong_alphaspec_normal_emissive` adds its emissive
map", last paragraph; [water.md](../../docs/rendering/water.md), "The 'rim' is not the edge".

## Open

- Altima's violet band (box `533,172,541,196` at the `altima2c` pose, original 35.4 / 34.7 / 60.4,
  ours 16.3 / 16.3 / 18.0) and the violet dotted line along the far edge. Read as fc18's specular
  `SpecTint * liveLighting0specular * D.a * lm.a * sat(R.L)^70` on the run-off picture's alpha
  patch: the band's shape is that patch. With `liveLighting0` = the `.envsettings` sun, the lobe is
  zero over the whole frame in ours, so the original binds another light there (confidence 45).
- fc16's and the DLC circuits' `diffuse_normal_specular`'s specular and `s.w` terms are wired (program 40), and fc18's with its
  `SpecTint` since 2026-12-22. The band's pose was not re-rendered with it: that is the first step now.
- The orange marks on Altima's road at the same pose are not read (candidates: a decal family,
  `fc18_Blend_TrackSurface_Decal_Lerp`, or the pads).
- Omega's fc16 emissive add is **checked, applies, not wired**: its lightmapped pixel program
  (`data00.psarc`, `gcn_dump --at 0xad44`) ends `E + light * D + spec` (E unsquared), but a PS4
  fc16 submesh binds its normal map third (`psp2::normal_map`), so `E` needs a binding of its own:
  2048's now rides the fourth (`psp2::nova_phong`, Vita only).
- Omega: its fc16 programs read the same uniforms; whether Omega binds the same light is not
  checkable without a readout.

## Next Steps

1. ~~Find the param-table writer~~: done 2026-12-07. `Environment_UploadLightingParams` (`0x81018792`) fills
   `liveLighting0specular` from `Lighting.Sun specular colour` every frame (live-poked at Empire Climb;
   [lighting-schema.md](../../docs/ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "Where the sun reaches a
   shader"). So on Altima the lobe's colour is the sun's specular as ours feeds it, and the violet band is not a second
   light in this upload: read what else writes slot `0xf` per draw (a region light table, as `fogColour` has), or
   whether the band is a different term of fc18.
2. If it is a per-region or per-object light, find its data on the disc (a light list in
   `altima/` or the `.envsettings`), then wire the lobe with that colour and direction.
3. ~~Measure `s.w`~~: done 2026-12-07, it is `Lighting.ShadowLight diffuse nova scale` (`DAT_815195f4`, live 0.30 at
   Empire Climb, lighting-schema.md above).
4. A Vita3K pair at the pose is optional (three boots hung on 2026-11-19 at load average 22-26);
   water.md's box means are the original's numbers; no original frame of the pose is kept under
   `data/reference/` yet (adopting one is the lead's step).
