---
status: ready-to-wire
titles: [all]
updated: 2026-12-29
summary: "Water: Omega/2048 planar reflection, borrowed laws on Pulse and Pure (lane 8), Omega Zone model and several frame checks open"
categories: [rendering, frontend]
size: XL (60)
difficulty: medium (55)
---

# A per-title `Water` setting: what each choice draws, and the lanes that build it

2026-11-17, lane `water-re` (measure). The recovered laws, the census and the
confidence scores are in [water.md](../../docs/rendering/water.md) and
[caustic-pass.md](../../docs/ghidra/functions/psp-pulse-usa/caustic-pass.md).
This thread is the plan: the setting, HD's and 2048's and Omega's own laws, Pulse's and Pure's caustic pass and
own-design `enhanced` water have landed (water.md); what is left is below.

## The maintainer's request

Each title gets a `Water` setting with `off`, `original`, `HD`, `2048`, `Omega`,
default `original`. A choice that needs original assets is offered only when
that disc image is present. An own-design water for Pure and Pulse is optional
and TBD.

## What each choice draws

| Choice | Law | Assets it needs | Offered when |
| --- | --- | --- | --- |
| `off` | the surface's constant colour or texture, lit, no wave normal, no scroll, no reflection, no caustic pass (what is drawn today on every title) | none | always |
| `original` | the title's own law (water.md): Pulse textures plus Vostok Reef's caustic pass; Pure textures plus Vineta K's caustic pass; HD taps plus planar or sky reflection; 2048 one scrolled tap; Omega two taps plus Fresnel planar reflection | the title's own disc | always |
| `HD` | HD's sea law: two `dc_waternormalmap` taps at `u + 0.05 t` and `1.15 (-u + 0.05 t)`, sun diffuse and specular, reflection | HD's `dc_waternormalmap.gtf` (and `waves2.gtf` for Vineta K) | the HD image is present, and the title is not HD |
| `2048` | 2048's `fc15` law: one `water_lapping_waves2_n` tap at `u + 0.05 t`, sun diffuse and specular, no reflection | 2048's `water_lapping_waves2_n.gxt` | the 2048 package is present, and the title is not 2048 |
| `Omega` | Omega's `reflectplane_mid` law (read, water.md "Omega (PS4)"): two `.ag` taps at `+-u + 0.05 Speed t`, Phong highlight, reflection at `Strength (Min + Scale (1 - N.V)^Power)` | Omega's `dc_waternormalmap.gnf` and its instance numbers for the circuit | the Omega package is present, the title is not Omega, **and a borrower draws it** (none does: lane 8's lender loader) |

A choice equal to the title's own `original` is dropped from that title's row,
not shown twice. All three later-title choices borrow a normal map, so none is
"needs no assets"; the own-design option below is the one that would be offered
with no other disc.

### Which surfaces are water on a title that borrows a law

Never by guess. Per title, a table the title package owns and the loader
injects:

- **HD:** by program facts, as `mesh::rcs::water::is_water` does today. The sea
  is "declares `screenSpaceReflectionTex` (`0xec2b3fc2`) and `DiffuseTexture1`
  (`0x06a77e50`), reads both material samplers as normals". Amphiseum's `water`
  is "declares `paraboloidReflectionTex`, `NormalTexture2` (`0x62ae87a7`) and
  `ColourConstant`".
- **2048:** by the program's declared interface (`oag_rcs::gxp::sampler_use`
  already separates the eight lighting-only families): `NormalMap` plus `time`
  plus `ColourConstant` or `Watercolour`.
- **Omega:** by the GCN program's declared names (`oag_rcs::gcn`):
  `screenSpaceReflectionTex` with a `NormalMap*` or `DiffuseTexture1` sampler,
  or 2048's rule on the Zone models.
- **Pulse:** the caustic bit (`Batch::header_flags & 0x04`) for the caustic
  pass; for a borrowed law, the batches whose material binds one of the
  embedded textures the census names (`NewSeaTest`, `sea`, `water`), as a
  per-circuit list in `oag-pulse`. **Lane 8 must confirm each name on a frame
  first** (a census by name says the texture ships, not that it is the sea
  sheet).
- **Pure:** the open sea is the `sea` class node on Vineta K and Blue Ridge, not a texture
  list: `AAdc_Water` and `AAdc_WaterDark` are Vineta K's section 33 and 55 sheets
  ([water.md](../../docs/rendering/water.md), "Pure: the `sea` node"). The node is drawn with
  the original's passes under `original` and the borrowed laws and with `enhanced` water under
  `enhanced` ([water.md](../../docs/rendering/water.md), "Pure's open sea"); a borrowed law on
  it is not offered (`mesh::vex_sea` holds the draws).

### Where the borrowed law's numbers come from

HD authors `ColourConstant`, `Reflectivity`, `SpecularColour` and
`SpecularPower` per circuit. For a circuit the lender also ships (Moa Therma
between Pulse and HD, Vineta K between Pure and HD, for example; the pairing
table is lane 8's to write), read the lender's own instance for that circuit
off its disc. For a circuit it does not ship, the
values are **chosen, not measured**: the lender's Moa Therma instance, with the
colour replaced by the borrower's own water texture's mean. Say which in the
loader report.

### Reflection on a title with no reflect set

Pulse and Pure author no reflect set and no sky paraboloid. Under `HD` or
`Omega` they reflect the title's own sky cube only, resampled to the dual
paraboloid `mesh::sky_paraboloid` builds (chosen, not measured; Amphiseum's
`water` is the HD precedent for a sea that reflects only the sky). A planar
pass over Pulse geometry is `enhanced`'s alone (water.md, "Enhanced: the planar reflection");
a borrowed law has none.

## Left over from the own-design water

Whether Vostok Reef's caustics extend to other underwater sections, one look or one per circuit, the sun being fixed
in the world (a glint shows only on the sun's side), and an `enhanced` for HD, 2048 and Omega (their `original` draws
its own; `Title::water.enhanced` empty keeps it unoffered there).

## Open

- HD's planar reflection is drawn (water.md, "The planar reflection, drawn"). Left: who fills the reflect list and how
  it is culled (ours skips the frustum), the refract job below `h` on a sea circuit, the target's frame cost at
  800p/1080p/4K, and Omega's and 2048's copies.
- The planar reflection is read on HD Moa Therma (water.md, "The planar reflection, read off
  live frames"); unread: Chenghou's and Modesto's seas (recipe there), bit 1 as the mirror, and
  Omega's and 2048's copies of the same passes.
- Omega's own sea is drawn under `original` on its 2048 circuits. Still open from it: the planar term (the sky stands in), what Omega's
  `reflectProject` holds (the program hands it `eye - P`), HD's law through `psp2` for
  `reflectplane_dc_seawater` (Park, the HD circuits) and the shore strip
  `reflectplane_rt_seawateredging`, and a frame of the original (shadPS4) to set the stand-in
  against. **The patch re-ships the sea materials as a different compile; read the patched
  extraction.**
- **The `omega` choice on 2048's circuits is checked, applies, not wired**: the law fits the
  Vita meshes, but no lender's archive is opened in a race load, 2048 has no sky map, and the offer is gated per law, not per borrower. Recipe: water.md,
  "Omega (PS4)", "The 2048 side". It belongs with lane 8 (the same loader).
- **Omega's Zone `fc17` edge is wired as its Zone permutation reads it** (the scrolled alpha
  chain, 5 batches on Altima's Zone model) and **not seen on a frame**: a Zone race on an
  Omega 2048 circuit loads the race model, not `trackZone.rcsmodel`. Whether the Vita's Zone
  permutation also drops the mapped normal and highlight is unread.
- 2048's `fc17` edge and sea are read whole and drawn (water.md, "2048 (Vita)"; the lane pairing
  of `pa0.w`/`pa4.w` is 88). **Compared against a Vita3K frame of Altima's pond, 2026-11-18
  (`w2048-fc17`):** the edge authors its own `Watercolour` (the "unauthored" note was wrong, the
  stand-in is gone), and the edge and the `fc15` basin were dark because the colour uniform was
  squared as a picture is; the programs multiply it raw. Wired on kinds 6, 7 and 8: the edge is
  within 2.5 levels of the original on three of four boxes, the basin within 2.4 (water.md,
  "The constant is not squared"). Left open by it, none of it started:
  - **Omega's seas (kinds 9 and 10) still pass their constant through the sRGB decode** where
    Omega's programs multiply it raw: checked, applies, not wired. One `select` arm in
    `shade.wesl`; what is missing is a frame of Omega's own sea to set it against.
  - **The lavender band on the pond's rim is not water.** It sits on the road's run-off strip
    and wall (`fc18_phong_alpha_tintspec_normal_specpow`, `fc16_phong_alphaspec_normal_emissive`);
    the original also draws a violet dotted line along the far track edge and teal and orange
    marks on the road that ours does not at the pose `-250,25,1385,-15`. **The violet is closed
    (2026-12-23): Vita3K reads past a texture's last level**
    ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The short-level fault over the compare
    pairs"). Only the orange marks are unread; do not chase the violet in the shaders.
  - Altima's glint, scroll, waterfalls and foam are measured and drawn (2026-12-24, water.md, "Against the
    original"). Left from it: our glint's sparkles are sharper than the original's (spread 20 against 14, up to 5 levels
    bright), and the shore's scroll is not checked on a frame.
  - Park's, Queens Mall's, Tower's and Square's seas take the same light and have no original to compare.
- Pure's caustic pass on Vineta K ([caustic-pass.md](../../docs/ghidra/functions/psp-pure-usa/caustic-pass.md)). Open: a PPSSPP GE list of the tunnel seabed (the picture is confidence 70), and the `(int)(t * 30) & 0xf` binder in Pure's executable.
- Pulse's caustic pass is read on the PSP code and drawn for the PSP download pack only; the PS2 keeps it
  switched off (caustic-pass.md, "The PS2 never draws it").
- Pure's `sea` node: whether a borrowed HD law should replace it on Vineta K is not decided
  (`enhanced` draws it since 2026-11-30). Open on the `enhanced` picture: no sun streak toward the
  horizon. Pulse's `enhanced` seas keep the full glint (water.md, "The pale patches", toned Pure's open sea
  alone). Moa Therma shows white speckle clusters near the camera, possibly the same glint; not knocked
  out on Pulse.
- `enhanced` has its own look from below since 2026-12-01
  ([water.md](../../docs/rendering/water.md), "Enhanced: from below"); Pulse's listed seas lie
  below their racing lines, so only Vineta K shows it in a race. Not judged by the maintainer yet.
- `enhanced` waves flow with the original's texture-offset track since 2026-12-15
  ([water.md](../../docs/rendering/water.md), "Enhanced: the water flows"): Moa Therma, `06_Track` and
  Talon's Junction's river (not Fort Gale or Pure, which author none). Open: one velocity a texture,
  so `06_Track` (89 degrees of spread) and the river's bends are carried one way; not captured on
  Moa Therma or `06_Track`; no Deck, phone or 4K frame cost.

- **`enhanced` water's planar reflection** (water.md, "Enhanced: the planar reflection"). Not
  captured: the `16_Track` river and a reversed circuit (their load tests assert the pass). Craft
  are not mirrored. No frame cost on the Deck, a phone, at 4K or in split screen. On Pulse's menu
  skin the REFLECTION RESOLUTION label runs into the row's arrows, as SCREEN FILTER STRENGTH's does
  there: a label-fit question for the skin. Since 2026-12-29 the pass runs only where a view shows
  water (water.md, "The mirror is drawn only where water shows"); water hidden behind scenery still
  draws it, so Moa Therma saves nothing. Not captured with the skip: look-back, photo mode, replay,
  wreck and finish cameras, a mod's portal view.

- **2048's Moa Therma, Ubermall and Chenghou seas miss their planar reflection** (`Reflectivity *
  tex(screenSpaceReflectionTex)^2`, water.md, "2048's Vineta K"): taps, colour and highlight are drawn, the target is
  not, and none of the three has an original frame (Moa Therma's pools show from the racing line at tick 1000).
  `vanim_diffusealpha_emissive` (Ubermall) has no reader.

## Next Steps

Ranked. Hours are for one member on an idle machine. Numbers are the plan's lane numbers.

- **Lane 1 leftovers (HD sea).**
  - Under `off` the non-lightmapped seas add `DiffuseTexture1` (a normal map) as a glow; kept, since `off` must stay
    today's look.
  - `water_noref`'s own glint (`sat(a * 0x697f57e3)`, power `0x2a2dc10b`): the generic specular stands in.
  - 2048's downloadable seas read their two taps now (`oag_rcs::gxp::dc_sea`, water.md, "2048's Vineta K"); Omega's
    copies of HD's law still have no reader in `psp2`, and their literals are unread in GCN.
- **Lane 2 leftovers (setting).** The front-end capture route (`capture.rs`) reads no water setting. A choice is
  hidden until its law is drawn (`mesh::rcs::water::is_drawn`): lane 8 flips `Hd`, `Vita2048` and `Omega` when their
  first borrower draws, and the menu test `with_every_lender_present_only_drawn_laws_are_offered` grows its list.
- **Lane 3 leftovers (HD reflection target).** What Chenghou's and Modesto's sea draws bind (no sea in any frame;
  the recipe in water.md names a visibility-set scan, then `scripts/hd-sea-place-dump.py` and
  `hd-sea-reflect-read.py`), Modesto not booted, and bit 1.
- **Lane 4: planar reflection for 2048 and Omega** (`oag-wire`, opus, 6 h; the HD target in `scene::behind_glass` is
  the mechanism to reuse). A mirrored pass over `wohdmeshreflect` meshes (`psp2::refraction_only`'s split
  generalised), sampled through `reflectProject` with the `distortion` offset. Acceptance: target set equals the
  flagged set per circuit (Omega 268, 73, 30, 38, 45, 24; 2048 353 and 52), no target on a circuit with none, frame
  cost quoted at 800p, 1080p and 4K.
- **Lane 5 leftovers (2048 water).** A frame pair on Altima at two times for the ripple scale and scroll, and the
  four items under "Open".
- **Lane 8: borrowed laws on Pulse and Pure** (`oag-wire`, opus, 8 h). Confirm each water texture name on a frame,
  add the per-circuit tables to `oag-pulse` and `oag-pure`, borrow the lender's normal map and per-circuit numbers
  through `oag-source`, sky-only reflection. Acceptance: with no lender image the row offers `off` and `original`
  only; with HD present, Pulse's Moa Therma under `HD` shows the scrolled taps on the sea batches and nothing else
  changes (capture diff against `original`).
- **Lane 9: Pure's caustic frames** (`oag-re`, opus, 3 h).
