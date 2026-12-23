---
status: measure
titles: [2048]
updated: 2026-12-23
summary: "Per-draw light selection is wired (2048 mall 21.10 to 19.65); open: the in-race list order, authored bounds, Empire Climb road_right +7.4"
size: M (60)
difficulty: medium (55)
---

# 2048's per-draw light selection: what is left after the wire

`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`, "The per-draw selection measured in a scratch build" has the numbers: `mall` whole-frame bias +2.92 to +0.24, `road_left` +9.5 to +4.8,
`road_bottom_l` +19.1 to +10.4, `road_right` +5.5 to +0.6; `empire-climb` is unchanged (14.00, `road_right` +7.40).

## Open

- Landed: the per-draw selection on 2048 and Omega (`engine-light.md`, "The per-draw selection, wired"): `mall` 21.10 to 19.65, `empire-climb` 14.00 unchanged; Omega `empire-climb-2048` 35.99 to 35.96,
  `queens-mall-2048` 42.22 to 42.60.
- Order after the start is unread: the grid order is kept (`Race::engine_light_cap_order`), chosen. Read it from Vita3K (`0x816aeee0` count, `0x816aea60` records) on a frame past the countdown.
- The bound is the loader's vertex box, not the authored `0x20`-byte record (equal where checked). Node-bound and skinned circuit draws take no light, as the originals
  (`weapon-lights.md`, "Which draws take them"). Unchecked: whether the sphere selector's callers (model instances, the craft) gate on anything.

## Open from the Quake and Bomb light read (2026-12-23)

Addresses are `vita-2048-eu-v104`; evidence in `docs/ghidra/functions/vita-2048-eu-v104/weapon-lights.md`.
The first two are the next lane, in this order.

1. **The Quake centre's lead.** The original's centre leads its node by `25 + 50 a / b` along travel; ours is HD's fixed `28.1` (`QuakeHit::RISE_LEAD`). The centre is the wave
   itself, drawn and lit alike, so this moves the wave, not a light offset. Recipe (read, then wire, 1 to 2 h): disassemble `0x8129264e` (the shift is at `0x812927f2`..`0x81292832` and
   `0x812929ce`; `a` `0x81948c98`, `b` `0x81948c9c`, speed `0x81948cac`), then read in `Quake_Init` / the launch `0x81201d84` what distance the node is sampled at, so the extra lead
   of `quake.md`, "Cross-title", is not counted twice. Then move our wave and its tests.
2. **Where 2048 lays the Bomb** (and so why the original's craft washes white in the blast). The local fire `0x811dbf92` (called from `0x8120ebd6`) passes row `+0x30` of the matrix at
   `craft + 4` to `Bomb_Drop` (`0x811dc030`..`0x811dc058`). First candidate: the rear anchor Pulse and Pure lay at (`laid_from_rear` is `UNREAD` for 2048). Recipe, either: find the
   writer of `+4` on the craft object; or in Vita3K break during a blast and read the two records at `0x816aea60` (count `0x816aeee0`, `0x24` bytes, xyz first) against the craft's
   position. If the lights are behind the craft, wire `laid_from_rear` for 2048 and read Omega's fire for the same store. If they are at the craft, read the hull's vertex program.
3. **The sphere selector's callers have no read gate.** Craft and other model instances pick through `0x81037524` (`0x813be044`, `0x813bb284`, `0x813bc964`). Recipe: check each
   loop for the `+0x0b` compares the box loops carry (`ldrb.w rN,[obj,#0xb]`, `cmp #2`, `cmp #3`) before its call. On Omega, `0x015e0d34` (in `0x015d90b0`) is read as the instances'
   path only (60): follow what fills the list at `0x01e668a0` (count `0x01e639d0`) and whether a circuit object can be in it. Omega's Quake vertex program was not disassembled for
   whether it lights the lifted vertex (`crates/rcs/examples/gcn_dump.rs`).
4. **Pictures not re-measured.** Node-bound and skinned draws lost engine light too, on every 2048 and Omega circuit; only `quake-launch` was re-rendered. Recipe: re-render the other
   `data/reference/2048-weapon-pairs` rows and the `mall` and `empire-climb` engine-light pairs of "The per-draw selection, wired", and compare with their recorded numbers.

`FUN_812924e8` (a 16-slot ring dropped along the wave on a `0.1` s timer) submits no light; what it drives is unread.

## Next Steps

1. Read the in-race candidate order from Vita3K (about 1 hour, capture).
2. The Empire Climb `road_right` +7.4 residual (+10.5/+6.4/+4.3 RGB, ours too bright and red) is not the selection. Candidates, ranked, unmeasured:
   1. ~~Light range or gain~~ measured 2026-12-08 (`engine-light.md`, "The light's gain against the original, measured"): ours' eight lights add about 15 to 20 % too much to the road (all-lights contribution original / ours 0.76 to 0.93 linear, equal in R, G, B; unlit road agrees to 0.9 to 2.6 grey), the lights are 76 % of `road_right`'s residual and about half of `road_left`'s and `road_bottom_l`'s. Each single light is low by about the same (slot 7 0.79 to 0.90, the player 0.81 to 1.04), so gain and falloff are not separated. Confidence 65.
   2. ~~Receiver combine~~ read 2026-12-08 (`engine-light.md`, "The receiver combine read against ours"): vertex program #21 and fragment #22 agree with ours; no factor there.
   3. ~~The upload of `DiffuseVertexLight0diffuse` / `position.w`~~ read and read live 2026-12-08 (`engine-light.md`, "The upload of the light's uniforms read, and read live", 90): a verbatim copy of the candidate record (colour to f16, `1/range` as is) in all seven draw loops; the live arena holds `(3.0, 0.5, 0.0999756)` and the record's `1/range`. No factor at the upload.
   4. Next, ranked, unmeasured: (a) ~~**`N` is never normalised in program #21**~~ measured 2026-12-08 (`engine-light.md`, "The road's normal length measured", 90): road |N| is 0.9945 (min 0.987), 0.5 % short, not 0.8 to 0.9; nothing to drop. Struck; was: **`N` is never normalised in program #21** (`pa6` is the attribute times three rows and word 31 dots it with a normalised `L`), ours normalises: census the road's vertex normal lengths and the draw's matrix scale in `tower/track.rcsmodel` (`fc16` #996/#997), no emulator, about 1 hour; if the world `|N|` is about 0.8 to 0.9 on the road, drop `normalize(normal)` for 2048's road programs and prove it on `road_right` with a red-first test on the pair cells. (b) ~~the program's f16 arithmetic~~ evaluated 2026-12-09 (`engine-light.md`, "The road program's f16 arithmetic evaluated over the road", 85): R = 1.000 +- 0.002 over all eight lights (0.975 for the dominant light, 0.992 with the un-normalised `N`): about 1 point of the 15 to 20 over the road, about 3 on `road_right` (0.974 share-weighted, confidence 70), same direction as the excess but small; not the cause, 15 to 17 points stay open. A clamp at 1.0 (red only, 12 % of red) does not fit the equal-RGB signature. Struck as the main cause. (c) ~~per vertex against per pixel~~ void: ours is per vertex too (`mesh.wesl`, `out.spu_light`).

## Next candidates after f16 (2026-12-09), ranked against the measured signature

The excess is light-only, equal in R, G and B, equal for a near and a far light, and the unlit road agrees to 0.9 to 2.6 grey. So **not** a texture gamma decode (it would scale prelit and sun too, and the
unlit road would disagree; the road path of `shade.wesl` was not read for a light term outside the `D^2` multiply, which is the one way it could differ), and not a clamp.

1. ~~Ours' light colour at the pair's tick~~ read 2026-12-09 (`engine-light.md`, "Ours' light colour at the pair's tick read", 85): the factor is 1.0 (no boost in the pair, `boost_blend` 0), so nothing to wire. Struck.
2. ~~The stage after the lit sum~~ read 2026-12-09 (`engine-light.md`, "The stage after the lit sum read", 55 for the number): same composite and same `E` on both sides, not the cause; but the earlier 0.82 / 0.85 / 0.91 gain ratios used an sRGB decode, and through the composite's own inverse they are 0.845 / 0.873 / 0.932 (`road_right` / `road_left` / `road_bottom_l`), so the excess is 2 to 3 points smaller (15.5 / 12.7 / 6.8 %). Struck.
3. **Next, ranked:** (a) the original's candidate list at the pair window 2.4 to 3.0 s (`0x816aea60`; colour and ranges read only at 1.76 s; capture, Vita3K, about 1 hour); (b) per-pixel frames of the `--ram-hold-zero` cells inverted through the composite, replacing the region-mean estimate (capture, about 2 hours). Not ready to wire.
