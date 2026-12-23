---
status: measure
titles: [2048, omega]
updated: 2026-12-23
summary: "2048 pairs under 10 mean grey: fresh baseline, error by region and cause, one lane per cause; scenery shading is the big term"
size: L (50)
difficulty: hard (60)
---

# 2048's comparison pairs against the under-10 target, ranked by cause

Goal (2026-12-13): every 2048 comparison pair's mean grey difference below 10, race pairs first. This thread is the
measurement that opens that chain; no renderer code changed. Pictures are the pair set's own `theirs.png` and `ours.png`
(`data/reference/compare-page/2048-vita/<pair>/`).

## Method

- Ours re-rendered for all 27 pairs at `97412777d` with each pair's recorded flags, on a copy of the pair set
  (`compare-rerender-ours.py --no-page <copy>`; headless, no emulator).
- **The fresh frames are pixel-identical** (`magick compare -metric AE` = 0) to the stored `ours.png` of all 27, which
  were rendered at `cd257b0d7`. The page manifests still print `f27a48e` scores; re-rendering on main adopts them.
- Mean grey is `compare_env.overlap_score`'s number. The split below reads 16-bit grey
  (`magick <png> -alpha off -colorspace Gray -depth 16 <grey.png>`, then absolute difference); the region parts sum to
  the pair's score. An 8-bit or alpha-on read drifts by about 0.01.
- Boxes are pixels on the 960x544 frame. A cause mask is exclusive (each pixel has one cause), taken in the order of the
  cause table's columns. A cause's number is an upper bound: the grey that pasting theirs over those pixels removes.
- **Falsifier used for "capture phase explains it":** ours rendered at `--ticks` 60, 100, 130, 150, 165, 200 on
  `metropia`, `talons-junction`, `amphiseum`, `moa-therma`. Mean grey moved by at most 0.8. Countdown phase is not the
  main term.

## The target's floor

Five circuits have two original captures of the grid (the private repository's history of `theirs.png`: the renamed
`8a2750d` capture and the authored `efa5a15` one). **Original against original is 3.66 to 5.09 mean grey**
(anulpha 3.66, amphiseum 4.12, tech-de-ra 4.64, modesto 5.00, talons 5.09). Part of it is roster and livery (the two are
not the same event), part animation: Amphiseum's lit blue floor panels at the left are dark in the other capture.
So "below 10" leaves about 5 grey of renderer error. Each floor is one capture pair per circuit (confidence 70).

## Baseline

| pair (`2048-vita/`) | manifest (`f27a48e`) | fresh | rmse | edge | needed to reach 10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `chenghou-project` | 9.96 | **9.94** | 0.091 | 0.20 | done |
| `tech-de-ra` | 12.74 | 12.72 | 0.106 | 0.22 | 2.7 |
| `metropia` | 13.42 | 13.40 | 0.097 | 0.21 | 3.4 |
| `anulpha-pass` | 13.87 | 13.61 | 0.096 | 0.19 | 3.6 |
| `dlc-vineta-k` | 13.78 | 13.71 | 0.112 | 0.19 | 3.7 |
| `empire-climb` | 13.99 | 13.93 | 0.100 | 0.16 | 3.9 |
| `talons-junction` | 15.78 | 15.75 | 0.147 | 0.21 | 5.8 |
| `sol-2` | 16.32 | 16.27 | 0.115 | 0.22 | 6.3 |
| `ubermall` | 16.47 | 16.49 | 0.126 | 0.28 | 6.5 |
| `modesto-heights` | 17.11 | 17.04 | 0.105 | 0.22 | 7.0 |
| `sebenco-climb` | 17.87 | 17.86 | 0.121 | 0.22 | 7.9 |
| `mall` | 18.82 | 18.73 | 0.124 | 0.13 | 8.7 |
| `moa-therma` | 20.66 | 20.68 | 0.130 | 0.26 | 10.7 |
| `mall-speed-pad` | - | 22.05 | 0.150 | 0.01 | 12.1 |
| `dlc-vineta-k-speed-pad` | - | 22.48 | 0.155 | 0.19 | 12.5 |
| `amphiseum` | 22.73 | 22.64 | 0.134 | 0.20 | 12.6 |
| `2048-pickup-missile` (HUD only) | 36.93 | 36.89 | 0.207 | 0.11 | capture |
| `zone-altima-z0` | - | 30.44 | 0.247 | 0.16 | 20.4 |
| `zone-altima-z7` | - | 33.16 | 0.222 | 0.15 | 23.2 |
| `zone-altima-z5` | 47.90 | 45.67 | 0.270 | 0.12 | 35.7 |
| `zone-vineta-k-z3` | - | 46.00 | 0.259 | 0.06 | 36.0 |
| `zone-vineta-k-z12` | - | 47.10 | 0.284 | 0.06 | 37.1 |
| `zone-vineta-k-z8` | - | 48.54 | 0.299 | 0.07 | 38.5 |
| `zone-vineta-k-z2` | - | 53.02 | 0.284 | 0.03 | 43.0 |
| `zone-vineta-k-z6` | - | 68.36 | 0.352 | -0.02 | 58.4 |
| `zone-altima-z2` | - | 63.27 | 0.332 | 0.07 | 53.3 |
| `zone-dlc-vineta-k-z5` (`2048-vita-zone-vineta-k-z5`) | 62.05 | 63.76 | 0.317 | 0.07 | 53.8 |

## Race pairs by cause

Boxes: `hud` = x0-245 y0-122, x800-960 y0-100, x10-95 y358-525, x605-950 y476-540 (the boxes include the scenery behind
the text; the text itself matches by eye). `rivals` = x30-240 y150-240, x300-370 and x590-660 y170-235. `gantry` =
x370-590 y110-170. `banners` = vineta x0-300 y130-185 and x570-960 y95-180; mall x105-185 y0-110, x230-370 y0-130,
x530-610 y0-70, x870-945 y0-100. `bars` = ours brighter by 50+ at y175-340, outside the hull box below y330 (talons, amphiseum only).
`flares` = theirs brighter by 50+ at x0-720 y140-245. `hull` = x300-665 y255-530. `black` = ours under 6 where theirs is
over 14. `road` = trapezoid (x420-540 at y175 to x-100-1060 at y544) below y175. `upper` = y0-175. `sides` = the rest.
Rivals and gantry boxes are used on the HD-lineage circuits only.

| pair | hud | rivals | gantry | banners | bars | flares | hull | black | road | upper | sides |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| amphiseum | 3.49 | 1.39 | 0.57 | - | 1.79 | 0.28 | 3.34 | 0.82 | 4.12 | 4.88 | 1.97 |
| anulpha-pass | 1.60 | 1.02 | 0.28 | - | - | 0.28 | 3.56 | 0.50 | 2.05 | 1.27 | 3.05 |
| chenghou-project | 2.40 | 0.94 | 0.49 | - | - | 0.23 | 2.29 | 0.03 | 0.78 | 1.74 | 1.05 |
| dlc-vineta-k | 1.44 | 1.03 | 1.12 | 2.07 | - | 0.64 | 1.83 | 0.19 | 1.00 | 2.08 | 2.32 |
| dlc-vineta-k-speed-pad | 3.90 | 0.61 | 1.83 | - | - | 0.71 | 2.38 | 4.99 | 2.77 | 2.50 | 2.78 |
| empire-climb | 1.44 | - | - | - | - | 0.57 | 4.25 | 0.49 | 2.59 | 2.34 | 2.23 |
| mall | 2.77 | - | - | 1.22 | - | 1.21 | 3.15 | 0.30 | 2.92 | 4.18 | 2.97 |
| mall-speed-pad | 4.40 | - | - | - | - | 0.34 | 5.29 | 0.07 | 2.87 | 5.27 | 3.80 |
| metropia | 1.75 | 1.00 | 0.69 | - | - | 0.27 | 2.45 | 0.52 | 1.36 | 3.46 | 1.89 |
| moa-therma | 2.84 | 1.69 | 0.74 | - | - | 0.34 | 4.39 | 0.18 | 4.51 | 3.01 | 2.99 |
| modesto-heights | 2.85 | 0.87 | 0.28 | - | - | 0.24 | 3.72 | 0.01 | 3.17 | 3.98 | 1.93 |
| sebenco-climb | 2.26 | 1.15 | 0.79 | - | - | 0.27 | 4.33 | 0.09 | 2.23 | 4.03 | 2.72 |
| sol-2 | 2.41 | 2.05 | 0.44 | - | - | 0.25 | 3.28 | 0.07 | 2.98 | 1.37 | 3.41 |
| talons-junction | 1.51 | 1.02 | 0.47 | - | 3.97 | 0.09 | 4.05 | 0.16 | 1.36 | 1.81 | 1.32 |
| tech-de-ra | 2.40 | 0.62 | 0.46 | - | - | 0.32 | 2.40 | 0.32 | 1.09 | 3.77 | 1.33 |
| ubermall | 2.48 | 1.19 | 0.61 | - | - | 0.32 | 4.19 | 0.37 | 2.53 | 2.59 | 2.21 |

Twin floor per column, mean of the five circuits, same pixels: hud 0.62, rivals 0.42, gantry 0.23, bars 0.11, flares
0.06, hull 1.26, black 0.04, road 0.64, upper 0.38, sides 0.81 (total 4.57).

## Ranked causes

"Net" is the sum over the 16 race pairs of the column less its floor: grey that a perfect fix would remove, summed.

| Rank | Cause | Net sum | Pairs | What is seen |
| --- | --- | ---: | ---: | --- |
| 1 | Scenery shading (road, upper, sides, and the scenery under the HUD boxes) | about 125 | 16 | No single frame term. Per-circuit sign: moa-therma darker (-12 to -18), amphiseum roof and road brighter (+20), sol-2 road and walls brighter. A robust per-pair `theirs = g * ours + c` fit of the scene (hull and HUD out) gives `g` 0.46 to 1.11 and removes under 1.2 grey on 11 of 16 pairs (amphiseum 6.9, mall pad 3.2, vineta pad 3.1, sol-2 2.4, moa 2.2). **No offset or gain fit is proposed.** |
| 2 | Hull | 35 | 16 | Two crafts, both signs: Feisar HD brighter in ours (talons +13, ubermall +10, amphiseum +8, vineta -5, moa -3; bar pixels excluded), bright chrome engine where theirs is dark; `feisar2048` (mall, empire) -2 and +5 with a pose offset (Empire 5 px, about 1 grey). All 16 race pairs' load reports say `track.probes` loads and lights the hulls, so probe loading does not explain the sign. |
| 3 | Rivals (rival boxes and `flares`) | 9 (+5) | 16 | The red engine glow is wired (lane 6); what is left is the unimplemented visibility ratio, and liveries and poses that differ (substituted events), which is capture. |
| 4 | Black where the original is lit | 8.5 | 16 | 5.0 of it is Vineta K speed pad's tunnel: the cyan hex glass is dark. Amphiseum's right wall is black (0.8). Elsewhere thin dark detail. |
| 5 | Countdown board | 5.7 | 13 | Theirs "3" on a teal board, ours "2" on a red one. The tick sweep found no matching tick and moved the score under 0.8, so capture phase is not shown to be the cause. |
| 6 | Start-grid bars (done, lane 1) | 0.3 left | 2 | Were untextured constant materials drawn white. |
| 7 | Missing banner art | 3.3 | 2 | Vineta K's red advert bands draw with no logos (Mall's banners are done, lane 2). |

## Lanes

Each lane re-renders the named pairs and reports the box before and after. Ranks 1 and 2 change sign by circuit, so
lanes 3 and 4 start by auditing the chosen and inherited terms on their path for a compensating one, and propose no new
fit. Every lane also checks Omega (named pair) and says which of the four outcomes.

1. **Start-grid bars: done (2026-12-13).** They were untextured constant materials drawn white
   (`diffuse_spec_constant`, `fc05_colour_lambert`), now bound
   ([rcsmaterial.md](../../docs/formats/rcsmaterial.md), "2048's constant diffuse families"). Mean grey
   `talons-junction` 15.75 to 10.85, `amphiseum` 22.64 to 20.79, `ubermall` 16.49 to 16.04; bars box 3.97 to 0.35 and
   1.79 to 0.20 (Talons' 0.35 against a target of 0.3 is the hull above y 330, lane 4's). Left: (a) `diffuse_spec_constant`'s specular term; (b) Omega's 2048 circuits still draw
   `fc05_Colour_lambert` white (same shape in GCN, instructions unread, `data04`/`data05`); (c) the other 2048 colour-only families
   (`fc05_simplecolouremissive`, `fc05_colour_phong`, `fc01_colour_emissive`, `cf_constantcolourglow`,
   `dc_metallic_noref`) are unread and still white, a likely part of lane 3 (amphiseum keeps 89 unbound draws, Moa
   Therma 146).
2. **Banner and flag art: Mall's banners done (2026-12-14, `2048-banners`); Vineta K's logos open.** Mall's
   hanging banners were skinned meshes drawn at the origin
   ([2048-rcsmodel.md](../../docs/formats/2048-rcsmodel.md), "The Vita's skinned banners"); `mall` 18.83 -> 17.20, its banner box 2.135 -> 1.466.
   The 0.8 target for that box is **not met**: the remainder moves only 1.38 to 1.61 with the sway phase and no shift
   of ours lowers it; its cause is unread (the pair's grid pose is not matched).
   **Open:** `dlc-vineta-k`'s red advert bands draw without logos (box above, 2.07, target below 0.8). No DLC circuit has
   a skinned mesh, so it is another cause; step 1 is the draw census at that box. Falsifier: the draws exist and already
   sample the logo texture. `fc07_lambert_alpha_uvanim_5x5colume` (Mall's flipbook flags, two-triangle quads far down the
   straight) now plays one frame at a time at its `frameRate` (`2048-material-params.md`, "The flipbook") and cuts out by its sheet's alpha ("The flags cover by their own
   alpha"; `fc08_effects_crowd` and four weapon or tube families sample the same way and are not wired). Omega: `vineta-k`. (status re-first; sonnet census, opus if a program must be decoded; size S (40).)
3. **Scenery shading, one circuit at a time: two laws landed (2026-12-14, `2048-scenery-shading`), Moa short of its
   target.** (a) 2048 writes `Lighting.Nova prelit scale bias power` as four numbers and ours dropped the line on every
   circuit, so no 2048 circuit had its authored lightmap scale and bias: this was the per-circuit sign (Moa `+0.2`,
   Amphiseum `0.8 -0.2`)
   ([lighting-schema.md](../../docs/ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "`Lighting.Nova prelit
   scale bias power` is four floats"). (b) The DLC circuits' `diffuse_normal_specular` is program 40's law with
   `Texture2` as its normal map, exponent `Constant1` (Moa) or 32
   ([2048-material-params.md](../../docs/formats/2048-material-params.md), "Moa Therma's road is
   `diffuse_normal_specular` #16"). Mean grey main -> now: `amphiseum` 20.79 -> 11.61, `moa-therma` 20.68 -> 12.88,
   `sol-2` 16.30 -> 10.65, `metropia` 13.40 -> 10.43, `talons-junction` 10.85 -> 8.80, `sebenco-climb` 17.83 -> 14.59,
   `modesto-heights` 17.04 -> 14.60, `ubermall` 16.04 -> 15.55, `anulpha-pass` 13.61 -> 13.17, `dlc-vineta-k` 13.71 ->
   13.52, `dlc-vineta-k-speed-pad` 22.48 -> 21.18; the other five unchanged; none rose against main.
   (c) Moa's right wall: **closed (2026-12-14, `2048-moa-wall-lightmap`)**. Ours lit the DLC circuits that
   `data.psarc` also ships (Moa, Vineta K, Anulpha, Chenghou) with the base bake; the original draws the pack's
   ([archive-mount.md](../../docs/ghidra/functions/vita-2048-eu-v104/archive-mount.md), "A DLC pack's circuits shadow the
   base"). Mean grey before -> after: `moa-therma` 12.88 -> 12.24, `dlc-vineta-k` 13.52 -> 12.45,
   `dlc-vineta-k-speed-pad` 21.18 -> 20.86, `chenghou-project` 9.88 -> 9.86, every other pair unchanged. Moa's `road` + `sides` 4.38 -> 4.02 (target 3.5: **not met**).
   **Open:** (1) The grid offset (0.099 units on Moa) is 2048's missing PSP blend factor, parked on the branch
   `2048-grid-walk-exact` ([ai-locate.md](../../docs/ghidra/functions/vita-2048-eu-v104/ai-locate.md), "The record's
   weights are a whole sixth"): it fails two 2048 AI ground truths (Sol at Ace, a shield raise) and lifts Modesto by
   0.94. Next: find why Sol's craft stalls (opus, AI), then merge; a Modesto pose read (Vita3K walk to the Fury node
   `grid8_4_1`, `--read-pose`, stalls at the title on most boots) settles the rise. With it the pairs move `sol-2`
   -2.13, `moa-therma` -2.06, `metropia` -1.63. (2) `dlc-vineta-k-speed-pad`: theirs has a warm patch at the tunnel's
   far end: a weapon effect of the captured moment, not the circuit's (lane 5); the pack's bake darkens ours' road by 3 to 5 levels there. (3) Pack against patch order
   is unmeasured. Audit items not touched: the fog curve, the constant-colour products' sRGB step, the sea's specular,
   HD's blend factors, Amphiseum's blue pit panels and black right wall.
   Omega: Nova **checked, differs** (three numbers there, read already); `diffuse_normal_specular` **checked, differs**
   (HD's own Moa re-cooked, a larger program with `shadowLightDirection`, unread).
   (d) **Track roads, walls and lit buildings: done (2026-12-22, `2048-scenery-light`).** Nine files compile program 40's law
   and four Lambert files add their own emissive
   ([2048-material-params.md](../../docs/formats/2048-material-params.md), "The files that compile the program-40 law", "The
   lit walls' own emissive"). `modesto-heights` 15.12 -> 12.18, `sebenco-climb` 13.23 -> 10.60, `mall` 16.47 -> 14.87,
   `mall-speed-pad` 19.80 -> 18.11, `empire-climb` 12.33 -> 11.62, `amphiseum` 9.67 -> 8.97; the road and side boxes' colour bias is
   within 1.1 on all three. **Not under 10**, and light is no longer the reason: `mall` is lane 8's pose (a best-shift block search
   takes 17.5 to 6.5). Largest families left: `fc06_lambert_simple` on `modesto-heights` (2.5, bias -0.4), the hulls (1.2 to
   1.5), Mall's banners (1.8), Sebenco's sign cycle (ours yellow, theirs blue, `upper`). Open: Amphiseum's own `track_wall`,
   Chenghou's `diffuse_normal_specularnew`, Moa's `dc_diffusenormalspecular` and `fc15_phong_alpha_spec_normal_specpow` have the shape and are not admitted;
   the `s.w` lobe's square on draws without the track bit (under 0.1 grey); Omega's copies (checked, applies, not wired).
4. **Feisar HD hull: done (2026-12-17).** The hull drew HD's recompiled ship materials as plain pictures, and the gloss
   of every 2048 hull was the picture's red lane instead of its alpha; the reflection was one node's image, sRGB decoded and upside down
   ([hull-colour.md](../../docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md), "The HD-lineage hull", "The gloss was the red
   lane" and "The reflection row"). `ubermall` hull 3.69 to 2.82, `dlc-vineta-k` 1.91 to 1.64, no race pair above its
   baseline. Left: Talons Junction's hull is still brighter in ours (+8.6): its blue engine light and bay; the engine light's
   random range differs per frame, so a pair cannot settle it. `2048_ship_paint_matt` and
   `detonator_diffuse_vcol` take `diffuse_vcol`'s dull row since 2026-12-17 (no race pair moves; the Zone craft's engine struts go dark as in the
   original). Omega: checked, differs.
5. **Vineta K tunnel glass: done (2026-12-23, `vineta-k-2048`).** The panes' cyan is the alternate fog and their darkness
   the glass's square ([refraction-pass.md](../../docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md)). MEASURED.
   The warm light at the far end is a weapon effect the capture caught (eight originals at the pose have none).
6. **Rival engine glow: done (2026-12-14, `2048-rival-engine-glow`).** 2048's sprite flare has its own law (distance
   window 12 to 252 units, linear view dot, size clamp, `Ships/ShipEffectsTweaks.txt`), now wired; HD's inherited law
   drew none past 30 units ([engine-flare.md](../../docs/ghidra/functions/vita-2048-eu-v104/engine-flare.md)). `flares`
   below 0.2 on 9 of the HD-lineage and `mall` pairs, 0.2 on two. What is left, Omega included:
   [2048-engine-flare-what-is-left.md](2048-engine-flare-what-is-left.md).
7. **Countdown board (status measure; sonnet; size S (40)).** Theirs a teal "3", ours a red "2" at the recorded tick.
   Owner: `omega-and-2048-start-gantry-countdown-cards.md`. Target: `gantry` below 0.3 on the HD-lineage pairs.
8. **Capture fixes (status measure; capture; size M (50)).** Not render lanes: (a) `2048-pickup-missile` is a mid-lap
   original against ours at the start; score the pickup disc box only or recapture at the same state; (b) `mall`'s scene
   sits 9 px higher in ours' alignment search (edge correlation 0.18 to 0.33), `mall-speed-pad` 5 px; (c) substituted
   grids' rival roster; (d) the Zone pairs' camera (below).

**Cheap lanes alone do not reach the target.** Lanes 1, 2, 6 and 7 and the tunnel glass remove at most about 25 of the
summed net, and no grid pair needing more than about 5 grey gets under 10 without lanes 3 and 4.

## Zone pairs

Rows are owned by `2048-zone-race-differs-from-the-original-ranked.md`; not re-derived here. A scene box x140-820
y110-250 correlates between -0.04 and 0.07 unshifted on all ten and at most 0.30 after a shift of up to 40 px, against
0.18 to 0.64 on the grid pairs: so **the Zone camera is probably not matched** (the low correlation is partly colour; the
Zone thread's eye-height note says the same), and a Zone pair's score is not a render metric until a capture lane pins
the camera (confidence 70). Colour differences are large enough to see regardless:

| pairs | thread rows that own it |
| --- | --- |
| `zone-altima-z0/z2/z5/z7` (native) | 2 (near road), 4 (hull), 6 (outline), 3 (sky) |
| `zone-vineta-k-z2/z3/z6/z8/z12`, `zone-dlc-vineta-k-z5` (HD-lineage) | 11 and 1 (road), 4 (hull), 8 (pad) |

The hull is dark in ours against white in the original on every HD-lineage Zone pair (row 4): the hull box's signed
bias is -40 to -72.

## Open

- Every number above is from one original capture per pair (the floor from two).
- Not done: an Omega re-render (its stored pairs were read for the bars only); whether HD's own grid shows the bars; a
  split of the HUD boxes into text and background.

## Next Steps

1. Spawn lane 2 (visible), then lane 3 on Moa Therma once `2048-live-light-specular.md` is settled.
2. Re-render the pair set on main so the page stops printing `f27a48e` scores:
   `python3 scripts/compare-rerender-ours.py --only 2048-vita`.
